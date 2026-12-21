use noot_dsp::{Bar, Overtone, Place, Strike, approach, db_to_gain};
use noot_module_api::*;

const VOICES: usize = 8;
/// A voice that is cut fades out over this long, so that it does not click.
const CUT_MS: f32 = 4.0;
/// A sounding note that is moved between left and right takes this long to get there.
const PAN_MS: f32 = 5.0;
/// A skin that a hand is put on dies away in this long.
const DAMPED_S: f32 = 0.12;
/// A note that is played more softly is struck with a softer mallet, by up to this much.
const SOFTER: f32 = 0.4;
/// The skin is not struck nearer to its edge than this share of the way from the middle.
const EDGE: f32 = 0.95;
/// How much shorter a note rings for each octave it is higher (1 is half as long).
const FALLS: f32 = 0.5;

pub const MALLET: usize = 0;
pub const AT: usize = 1;
pub const RING: usize = 2;
pub const KEY_UP: usize = 3;
pub const VOLUME: usize = 4;

pub const RINGS_ON: f32 = 0.0;
pub const DAMPS: f32 = 1.0;
const KEY_UPS: [Str; 2] = [Str::new("rings on"), Str::new("damps")];

/// One way the skin of a kettledrum moves: how many lines across it stay still and which
/// of the rings that stay still its edge is, where that is on the curve that gives its
/// shape, how many times the pitch of the note it sounds at, how loud it is where it moves
/// most, and how many seconds it rings at middle C.
pub struct Mode {
    pub lines: i32,
    pub zero: f64,
    pub ratio: f32,
    pub level: f32,
    pub ring: f32,
}

const fn mode(lines: i32, zero: f64, ratio: f32, level: f32, ring: f32) -> Mode {
    Mode { lines, zero, ratio, level, ring }
}

/// The eight ways of moving that are heard most, as measured on kettledrums (Rossing, "The
/// Science of Percussion Instruments"). The note that is heard is the one with one line
/// across the skin. The kettle and the air tune the ones with two, three, four and five
/// lines to a fifth, an octave, a tenth and a twelfth above it, which is why the drum has
/// a pitch. Those ring for longer than the note itself. The ones with no line move the air
/// in and out of the whole skin, so they are loud for a moment and gone: that is the thump.
pub const MODES: [Mode; 8] = [
    mode(0, 2.405, 0.85, 0.5, 0.18),
    mode(1, 3.832, 1.0, 1.0, 1.3),
    mode(2, 5.136, 1.51, 0.55, 1.6),
    mode(0, 5.520, 1.68, 0.2, 0.2),
    mode(3, 6.380, 1.99, 0.35, 1.9),
    mode(1, 7.016, 2.09, 0.15, 0.45),
    mode(4, 7.588, 2.44, 0.2, 2.1),
    mode(5, 8.771, 2.89, 0.1, 2.2),
];

/// The most each shape moves anywhere on the skin, by its number of lines.
const MOST: [f64; 6] = [1.0, 0.5819, 0.4865, 0.4344, 0.3997, 0.3741];

/// The curve that gives the shape of a round skin (a Bessel function of the first kind).
fn curve(lines: i32, x: f64) -> f64 {
    let half = x / 2.0;
    let mut term = (1..=lines).fold(1.0, |term, n| term * half / n as f64);
    let mut sum = term;
    for k in 1..40 {
        term *= -half * half / (k as f64 * (k + lines) as f64);
        sum += term;
    }
    sum
}

/// How much a mode moves at a place on the skin: 0 is its middle and 1 its edge. Next to
/// the most it moves anywhere.
pub fn moves(mode: &Mode, at: f32) -> f32 {
    (curve(mode.lines, mode.zero * at as f64) / MOST[mode.lines as usize]).abs() as f32
}

/// A stroke as it was asked for: the pitch of the drum, how hard it is struck, and the
/// mallet, the place and the ring that were set then.
#[derive(Clone, Copy, Default)]
struct Stroke {
    hz: f32,
    velocity: f32,
    mallet: f32,
    at: f32,
    ring: f32,
}

#[derive(Clone, Copy, Default)]
struct Voice {
    note: u32,
    /// The key of the note: a second stroke on the same drum goes to the same skin.
    step: i32,
    /// The key is still down.
    held: bool,
    /// Every note was told to stop: the skin is damped, whatever the switch says.
    stopped: bool,
    /// Counts up with every note, so the oldest voice can be found.
    started: u32,
    skin: Bar,
    stroke: Stroke,
    /// The stroke has not met the skin yet. It does so in this many frames.
    waits: Option<u32>,
    place: Place,
    /// Falls from 1 to 0 while a voice is being cut.
    fade: f32,
    cut: bool,
}

impl Voice {
    /// The stroke meets the skin, which goes on with what it was doing.
    fn land(&mut self, rate: f32) {
        let Stroke { hz, velocity, mallet, at, ring } = self.stroke;
        let modes = MODES.each_ref().map(|m| Overtone::new(m.ratio, m.level * moves(m, at), m.ring));
        let strike = Strike { mallet: mallet - SOFTER * (1.0 - velocity), at: 0.0, tube: 0.0, ring, falls: FALLS };
        self.skin.strike_again(hz, velocity, &modes, &strike, rate);
        self.waits = None;
    }
}

/// Kettledrums, worked out from a model of the skin.
pub struct Timpani {
    rate: f32,
    voices: [Voice; VOICES],
    notes: u32,
    gain: f32,
    seed: u32,
}

impl Module for Timpani {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.timpani", "Timpani").outputs(&[Port::stereo("out")]).params(&[
            Param::new("mallet", "", 0.0, 1.0, 0.4),
            Param::new("strike at", "", 0.0, 1.0, 0.75),
            Param::new("ring", "x", 0.25, 4.0, 1.0).exponential(),
            Param::switch("key up", &KEY_UPS, 0),
            Param::new("volume", "dB", -60.0, 6.0, -12.0),
        ]);
    const HELP: Help = Help::new(
        "Kettledrums. The sound is worked out from a model of the skin, not from a recording: the ways the skin of a kettledrum moves, how long each of them rings, and how much of each a stroke at one place brings out. Each note is a drum that is tuned to it. A second stroke on a drum that still rings adds to its ring, so notes that follow each other fast make a roll. Such a stroke meets the skin a few thousandths of a second late, by chance, as the hands of a player do. A note that is played harder is brighter as well as louder.",
        &[
            Str::new(
                "How hard the mallet is. A soft felt mallet gives a dark and round sound. A hard one gives a bright sound. A note that is played more softly sounds as if the mallet is softer. It is read when a note starts.",
            ),
            Str::new(
                "Where the skin is struck: 0 is its middle and 1 is its edge. A player strikes about three quarters of the way out, where the note is clearest. In the middle there is a dull thump with almost no note. It is read when a note starts.",
            ),
            Str::new(
                "How long a note rings, as so many times what is usual. A higher note rings for less time than a lower one. It is read when a note starts.",
            ),
            Str::new("What letting go of the key does: the note rings on, or a hand stops the skin."),
            Str::new("How loud the module is."),
        ],
    );

    const LISTING: Listing = Listing::new(group::SYNTH);

    const PRESETS: &'static [Preset] = &[
        Preset::new("Felt mallets", &[]),
        Preset::new("Soft mallets", &[Set::new(MALLET, 0.15)]),
        Preset::new("Wooden sticks", &[Set::new(MALLET, 0.9)]),
        Preset::new("Damped by hand", &[Set::new(KEY_UP, DAMPS)]),
    ];

    fn new() -> Self {
        Self { rate: 48_000.0, voices: [Voice::default(); VOICES], notes: 0, gain: 0.0, seed: 0x9e37_79b9 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        left.fill(0.0);
        right.fill(0.0);
        let mut from = 0;
        for e in p.events {
            let to = (e.offset as usize).min(frames);
            self.render(&mut left[from..to], &mut right[from..to], p.params);
            self.event(e, p.params);
            from = to;
        }
        self.render(&mut left[from..], &mut right[from..], p.params);

        let target = db_to_gain(p.params[VOLUME]);
        let glide = approach(20.0, self.rate);
        for (l, r) in left.iter_mut().zip(right) {
            self.gain += (target - self.gain) * glide;
            *l *= self.gain;
            *r *= self.gain;
        }
    }
}

impl Timpani {
    fn event(&mut self, e: &Event, params: &[f32]) {
        match e.kind {
            NOTE_ON => {
                self.notes += 1;
                // The drum of this note if it still rings, or a free voice, or else the one
                // that has been sounding longest.
                let rings = |v: &Voice| (!v.skin.quiet() || v.waits.is_some()) && !v.cut && v.step == e.step;
                let again = self.voices.iter().position(rings);
                let late = self.chance();
                let rate = self.rate;
                let voice = match again {
                    Some(at) => &mut self.voices[at],
                    None => {
                        let voice = self.voices.iter_mut().min_by_key(|v| if v.skin.quiet() { 0 } else { v.started });
                        let voice = voice.unwrap();
                        (voice.skin, voice.place) = (Bar::default(), Place::default());
                        voice
                    }
                };
                // A stroke that still waits meets the skin now, before the new one takes its place.
                if voice.waits.is_some() {
                    voice.land(rate);
                }
                (voice.note, voice.step, voice.started) = (e.note, e.step, self.notes);
                (voice.held, voice.stopped) = (true, false);
                (voice.fade, voice.cut) = (1.0, false);
                let hz = (e.pitch as f32).clamp(8.0, 0.1 * rate);
                voice.stroke = Stroke {
                    hz,
                    velocity: e.velocity.clamp(0.0, 1.0),
                    mallet: params[MALLET],
                    at: EDGE * params[AT].clamp(0.0, 1.0),
                    ring: params[RING],
                };
                // The hands of a player do not fall evenly to the thousandth of a second, so
                // each stroke of a roll meets the skin somewhere else in its turn, and on
                // the whole the strokes add. Strokes that fall just as a song places them
                // would all meet it at the same place: on one drum and at one speed every
                // stroke would push the skin on, and on another every stroke would stop it.
                // So a stroke on a skin that rings is up to one turn of the note late, by chance.
                match again {
                    Some(_) => voice.waits = Some((late * rate / hz) as u32),
                    None => voice.land(rate),
                }
            }
            NOTE_OFF => self.voices.iter_mut().filter(|v| v.note == e.note).for_each(|v| v.held = false),
            ALL_NOTES_OFF => self.voices.iter_mut().for_each(|v| (v.held, v.stopped) = (false, true)),
            NOTE_CUT => {
                self.voices.iter_mut().filter(|v| v.note == e.note).for_each(|v| (v.cut, v.waits) = (true, None))
            }
            NOTE_PAN => {
                self.voices.iter_mut().filter(|v| v.held && v.note == e.note).for_each(|v| v.place.move_to(e.velocity))
            }
            _ => {}
        }
    }

    /// A number from 0 to 1 that nothing can tell from chance.
    fn chance(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / (1 << 24) as f32
    }

    /// Adds every sounding voice into the two sides.
    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32]) {
        let rate = self.rate;
        let cut = 1.0 / (CUT_MS * 0.001 * rate);
        let pan = approach(PAN_MS, rate);
        let damped = (-6.908 / (DAMPED_S * rate)).exp();
        for voice in self.voices.iter_mut().filter(|v| !v.skin.quiet() || v.waits.is_some()) {
            let free = voice.held || params[KEY_UP] == RINGS_ON && !voice.stopped;
            let damp = if free { 1.0 } else { damped };
            for (left, right) in left.iter_mut().zip(right.iter_mut()) {
                match voice.waits {
                    Some(0) => voice.land(rate),
                    Some(frames) => voice.waits = Some(frames - 1),
                    None => {}
                }
                if voice.cut {
                    voice.fade -= cut;
                }
                if voice.fade <= 0.0 {
                    voice.skin = Bar::default();
                    break;
                }
                let sound = voice.skin.next(1.0, damp) * voice.fade;
                let sides = voice.place.next(pan);
                *left += sound * sides[0];
                *right += sound * sides[1];
            }
        }
    }
}
