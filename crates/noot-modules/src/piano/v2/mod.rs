use noot_dsp::piano::{Blow, Board, Key, LID_HZ, PianoNote, Stiffness};
use noot_dsp::{Place, approach, db_to_gain};
use noot_module_api::*;

const VOICES: usize = 32;
/// A voice that is cut fades out over this long, so that it does not click.
const CUT_MS: f32 = 4.0;
/// When every note is told to stop, a voice fades out over this long: the top keys have no
/// damper to stop them.
const STOP_MS: f32 = 150.0;
/// A sounding note that is moved between left and right takes this long to get there.
const PAN_MS: f32 = 5.0;
/// How long a sounding note takes to get to a new volume, in ms.
const VOLUME_MS: f32 = 20.0;
/// How fast the hammer is for the softest and for the hardest note, in m/s.
const SOFTEST: f32 = 0.25;
const HARDEST: f32 = 5.5;
/// The felt can be this many times softer or harder than it was measured.
const FELT_RANGE: f32 = 8.0;
/// The lid can let out high tones up to this many times lower or higher than was measured.
const LID_RANGE: f32 = 6.0;
/// The air is moved less by slow movement of the board: below this, in Hz, less and less.
const AIR_HZ: f32 = 200.0;
/// The board: its delays in ms, how long it rings in seconds, and how much of its high
/// tones it loses each time round.
const BOARD_MS: [f32; 8] = [2.9, 4.1, 5.3, 6.7, 8.3, 10.1, 12.7, 15.1];
const BOARD_S: f32 = 0.35;
const BOARD_DULL: f32 = 0.45;
/// How much of the strings goes into the board with the setting at 1.
const BODY: f32 = 0.2;
/// All the other strings, which sing along when the pedal lifts their dampers: the same
/// with longer delays. `STRINGS_S` is how long they ring with the pedal down, and
/// `DAMPED_S` with it up.
const STRINGS_MS: [f32; 8] = [17.3, 21.1, 24.7, 29.3, 33.1, 37.9, 42.7, 47.9];
const STRINGS_S: f32 = 6.0;
const DAMPED_S: f32 = 0.25;
const STRINGS_DULL: f32 = 0.6;
/// How much of the strings goes into the others with the setting at 1.
const RESONANCE: f32 = 0.18;
/// How far the lowest and the highest key are from the middle with the width at 1.
const WIDEST: f32 = 0.6;
/// The key in the middle of the 88, and how many keys there are to each side of it.
const MIDDLE_KEY: f32 = 64.5;
const KEYS_TO_A_SIDE: f32 = 43.5;

pub const HARDNESS: usize = 0;
pub const UNISON: usize = 1;
pub const STRETCH: usize = 2;
pub const RING: usize = 3;
pub const PEDAL: usize = 4;
pub const RESONANCE_OF: usize = 5;
pub const BODY_OF: usize = 6;
pub const KNOCK_OF: usize = 7;
pub const WIDTH: usize = 8;
pub const VOLUME: usize = 9;
pub const SING: usize = 10;
pub const LID: usize = 11;

pub const UP: f32 = 0.0;
pub const DOWN: f32 = 1.0;
const PEDALS: [Str; 2] = [Str::new("up"), Str::new("down")];

#[derive(Default)]
struct Voice {
    note: u32,
    /// The key is still down.
    held: bool,
    /// Every note was told to stop: the damper comes down, whatever the pedal says.
    stopped: bool,
    /// Counts up with every note, so the oldest voice can be found.
    started: u32,
    sounding: bool,
    strings: PianoNote,
    hz: f32,
    /// Where its key is between left and right.
    sides: [f32; 2],
    place: Place,
    /// Falls from 1 to 0 while a voice is being cut.
    fade: f32,
    cut: bool,
    /// How hard the key was struck, and how loud the note is against how loud that made it:
    /// a sounding note that is given a new volume is as loud as a key struck that hard.
    struck: f32,
    gain: f32,
    gain_to: f32,
}

/// A grand piano, worked out from a model of its hammers, strings and board as it plays.
pub struct Piano {
    rate: f32,
    voices: [Voice; VOICES],
    notes: u32,
    stiffness: Stiffness,
    board: Board,
    others: Board,
    /// The knock of the hammers, for the frames of one call.
    knock: Box<[f32]>,
    /// What the air does not pass on of each side.
    slow: [f32; 2],
    /// How much of the strings goes to the others, and how long those ring.
    to_others: f32,
    pedal: f32,
    gain: f32,
}

impl Module for Piano {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.piano", "Piano").outputs(&[Port::stereo("out")]).params(&[
        Param::new("hardness", "", 0.0, 1.0, 0.5),
        Param::new("unison", "", 0.0, 8.0, 1.0),
        Param::new("stretch", "", 0.0, 2.0, 1.0),
        Param::new("ring", "", 0.25, 4.0, 1.0).exponential(),
        Param::switch("pedal", &PEDALS, 0),
        Param::new("resonance", "", 0.0, 1.0, 0.5),
        Param::new("body", "", 0.0, 1.0, 0.5),
        Param::new("knock", "", 0.0, 1.0, 0.5),
        Param::new("width", "", 0.0, 1.0, 0.5),
        Param::new("volume", "dB", -60.0, 6.0, -6.0),
        Param::new("sing", "", 0.0, 1.0, 0.5),
        Param::new("lid", "", 0.0, 1.0, 0.5),
    ]);
    const HELP: Help = Help::new(
        "A grand piano. The sound is worked out from a model as it plays, not from recordings: a felt hammer is thrown at one, two or three stiff strings, and the strings move a bridge and a board. A note that is played harder is brighter as well as louder. A key that is struck again while it rings goes on from where its strings are. A note dies away fast at first and then slowly, as on a piano. Its figures were measured on recordings of single notes of a grand piano. Up to 32 notes ring at once.",
        &[
            Str::new(
                "How hard the felt of the hammers is. 0.5 is as it was measured. Lower is a softer felt, which gives a rounder and darker sound, and higher a harder one, which gives a brighter one. It is read when a note starts.",
            ),
            Str::new(
                "How far apart the strings of one key are tuned. 1 is as on a piano that was tuned well. At 0 they are the same, and a note dies away sooner and with no slow beat. Towards 8 the piano is more and more out of tune with itself, as in a bar. It is read when a note starts.",
            ),
            Str::new(
                "How far the tuning is stretched. The overtones of a piano string are sharp. So a piano is tuned a little low in the bass and a little high in the treble, to be in tune with itself. 1 is as it was measured, and 0 is equal temperament, which fits better with other instruments on low and high notes. It is read when a note starts.",
            ),
            Str::new("How long the notes ring: 1 is as it was measured. It is read when a note starts."),
            Str::new(
                "The right pedal. With it down the dampers are off all the strings: a note rings on when its key is let go, and the other strings sing along. The sustain pedal of a MIDI keyboard can move it: right click the name of this switch for MIDI learn.",
            ),
            Str::new("How loud the other strings sing along when the pedal is down."),
            Str::new("How much the wooden board rings with the strings."),
            Str::new("How loud the knock of a hammer is. It is heard most on the highest keys."),
            Str::new(
                "How far the low keys are to the left and the high keys to the right, as they are for the player. At 0 every key is in the middle.",
            ),
            Str::new("How loud the module is."),
            Str::new(
                "How long the overtones of a note ring on after the blow. 0.5 is as it was measured. Lower, the note is bright for a moment and then dull, more like a plucked string. Higher, it stays bright for longer. The first tone of a note rings as long at any setting. It is read when a note starts.",
            ),
            Str::new(
                "How much of the high tones comes out of the piano, as with a lid that is more or less open. 0.5 is as it was measured. Lower is duller and higher is brighter. It does not change how the hammer strikes: that is the hardness. It is read when a note starts.",
            ),
        ],
    );

    const LISTING: Listing = Listing::new(group::SYNTH);

    const PRESETS: &'static [Preset] = &[
        Preset::new("Concert grand", &[]),
        Preset::new("Soft felt", &[Set::new(HARDNESS, 0.2), Set::new(KNOCK_OF, 0.25), Set::new(BODY_OF, 0.6)]),
        Preset::new("Bright", &[Set::new(HARDNESS, 0.8), Set::new(LID, 0.75), Set::new(BODY_OF, 0.4)]),
        Preset::new(
            "Bar room",
            &[Set::new(HARDNESS, 0.7), Set::new(UNISON, 7.5), Set::new(RING, 0.7), Set::new(BODY_OF, 0.8)],
        ),
        Preset::new("With other instruments", &[Set::new(STRETCH, 0.0), Set::new(WIDTH, 0.25)]),
    ];

    fn new() -> Self {
        Self {
            rate: 48_000.0,
            voices: std::array::from_fn(|_| Voice::default()),
            notes: 0,
            stiffness: Stiffness::default(),
            board: Board::new(48_000.0, BOARD_MS, BOARD_S, BOARD_DULL),
            others: Board::new(48_000.0, STRINGS_MS, DAMPED_S, STRINGS_DULL),
            knock: Box::default(),
            slow: [0.0; 2],
            to_others: 0.0,
            pedal: UP,
            gain: 0.0,
        }
    }

    #[allow(clippy::disallowed_macros)]
    fn activate(&mut self, sample_rate: f64, max_frames: usize) {
        self.rate = sample_rate as f32;
        self.stiffness = Stiffness::new(self.rate);
        for voice in &mut self.voices {
            *voice = Voice { strings: PianoNote::new(self.rate), ..Voice::default() };
        }
        self.board = Board::new(self.rate, BOARD_MS, BOARD_S, BOARD_DULL);
        self.others = Board::new(self.rate, STRINGS_MS, DAMPED_S, STRINGS_DULL);
        self.knock = vec![0.0; max_frames].into();
        (self.slow, self.to_others, self.pedal) = ([0.0; 2], 0.0, UP);
    }

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        left.fill(0.0);
        right.fill(0.0);
        self.knock[..frames].fill(0.0);
        let down = p.params[PEDAL] == DOWN;
        if (self.pedal == DOWN) != down {
            self.pedal = p.params[PEDAL];
            self.others.ring(self.rate, if down { STRINGS_S } else { DAMPED_S });
        }
        let mut from = 0;
        for e in p.events {
            let to = (e.offset as usize).min(frames);
            self.render(from..to, left, right, down);
            self.event(e, p.params);
            from = to;
        }
        self.render(from..frames, left, right, down);

        let (body, knock) = (BODY * p.params[BODY_OF], 2.0 * p.params[KNOCK_OF]);
        let others = if down { RESONANCE * p.params[RESONANCE_OF] } else { 0.0 };
        let target = db_to_gain(p.params[VOLUME]);
        let glide = approach(20.0, self.rate);
        let air = 1.0 - (-std::f32::consts::TAU * AIR_HZ / self.rate).exp();
        for ((l, r), knock_in) in left.iter_mut().zip(right).zip(&self.knock[..frames]) {
            self.gain += (target - self.gain) * glide;
            self.to_others += (others - self.to_others) * glide;
            let strings = 0.5 * (*l + *r);
            let board = self.board.frame(strings * body + knock_in * knock);
            let sung = self.others.frame(strings * self.to_others);
            self.slow[0] += air * (*l - self.slow[0]);
            self.slow[1] += air * (*r - self.slow[1]);
            *l = (*l - self.slow[0] + board[0] + sung[0]) * self.gain;
            *r = (*r - self.slow[1] + board[1] + sung[1]) * self.gain;
        }
    }
}

impl Piano {
    fn event(&mut self, e: &Event, params: &[f32]) {
        match e.kind {
            NOTE_ON => {
                self.notes += 1;
                let hz = e.pitch as f32;
                // The key that rings at this pitch already is struck again. If there is none:
                // a free voice, or else the one whose key was let go longest ago, or else
                // the one that has sounded longest.
                let again = self.voices.iter().position(|v| v.sounding && !v.cut && v.hz == hz);
                let oldest = |v: &Voice| (v.sounding, v.held, v.started);
                let voice = match again {
                    Some(at) => &mut self.voices[at],
                    None => {
                        let voice = self.voices.iter_mut().min_by_key(|v| oldest(v)).unwrap();
                        // It may have been cut off while its strings rang.
                        voice.strings.forget();
                        voice
                    }
                };
                voice.note = e.note;
                (voice.held, voice.stopped, voice.sounding) = (true, false, true);
                voice.started = self.notes;
                voice.hz = hz;
                voice.place = Place::default();
                (voice.fade, voice.cut) = (1.0, false);
                // Strings that still ring at another volume come back smoothly.
                (voice.struck, voice.gain_to) = (e.velocity.clamp(0.0, 1.0), 1.0);
                if again.is_none() {
                    voice.gain = 1.0;
                }
                let key = Key::of(69.0 + 12.0 * (hz.max(1.0) / 440.0).log2());
                let pan = WIDEST * params[WIDTH] * ((key.note - MIDDLE_KEY) / KEYS_TO_A_SIDE).clamp(-1.0, 1.0);
                voice.sides = [1.0 - pan, 1.0 + pan].map(|side| side.min(1.0));
                let blow = Blow {
                    speed: SOFTEST * (HARDEST / SOFTEST).powf(e.velocity.clamp(0.0, 1.0)),
                    hardness: FELT_RANGE.powf(2.0 * params[HARDNESS] - 1.0),
                    apart: params[UNISON],
                    ring: params[RING],
                    sing: params[SING],
                    lid_hz: LID_HZ * LID_RANGE.powf(2.0 * params[LID] - 1.0),
                };
                voice.strings.strike(&key, hz, params[STRETCH], &blow, &self.stiffness);
            }
            NOTE_OFF => self.voices.iter_mut().filter(|v| v.note == e.note).for_each(|v| v.held = false),
            ALL_NOTES_OFF => self.voices.iter_mut().for_each(|v| (v.held, v.stopped) = (false, true)),
            NOTE_CUT => self.voices.iter_mut().filter(|v| v.note == e.note).for_each(|v| v.cut = true),
            NOTE_PAN => {
                self.voices.iter_mut().filter(|v| v.held && v.note == e.note).for_each(|v| v.place.move_to(e.velocity))
            }
            NOTE_VOLUME => {
                let louder = |v: &Voice| (HARDEST / SOFTEST).powf(e.velocity.clamp(0.0, 1.0) - v.struck);
                self.voices.iter_mut().filter(|v| v.held && v.note == e.note).for_each(|v| v.gain_to = louder(v));
            }
            _ => {}
        }
    }

    /// Adds every sounding voice into the two sides, and its knock into the knocks.
    fn render(&mut self, frames: std::ops::Range<usize>, left: &mut [f32], right: &mut [f32], pedal_down: bool) {
        let (cut, stop) = (1.0 / (CUT_MS * 0.001 * self.rate), 1.0 / (STOP_MS * 0.001 * self.rate));
        let (pan, volume) = (approach(PAN_MS, self.rate), approach(VOLUME_MS, self.rate));
        let (left, right, knocks) = (&mut left[frames.clone()], &mut right[frames.clone()], &mut self.knock[frames]);
        for voice in self.voices.iter_mut().filter(|v| v.sounding) {
            voice.strings.damp(voice.stopped || !voice.held && !pedal_down);
            for ((left, right), knocks) in left.iter_mut().zip(right.iter_mut()).zip(knocks.iter_mut()) {
                if voice.cut || voice.stopped {
                    voice.fade -= if voice.cut { cut } else { stop };
                }
                if voice.fade <= 0.0 || voice.strings.quiet() {
                    voice.sounding = false;
                    break;
                }
                let (sound, knock) = voice.strings.frame();
                let sides = voice.place.next(pan);
                voice.gain += (voice.gain_to - voice.gain) * volume;
                let level = voice.fade * voice.gain;
                *left += sound * level * sides[0] * voice.sides[0];
                *right += sound * level * sides[1] * voice.sides[1];
                *knocks += knock * level;
            }
        }
    }
}
