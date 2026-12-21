use noot_dsp::{Band, MIDDLE_C, Place, Pluck, PluckedString, approach, db_to_gain};
use noot_module_api::*;

const VOICES: usize = 12;
/// The lowest note a string plays. A lower one sounds at this pitch.
const LOWEST_HZ: f32 = 16.0;
/// A voice that is cut fades out over this long, so that it does not click.
const CUT_MS: f32 = 4.0;
/// A sounding note that is moved between left and right takes this long to get there.
const PAN_MS: f32 = 5.0;
/// A string that a hand damps dies away in this long.
const DAMPED_S: f32 = 0.12;
/// A note that is played more softly is plucked with something softer, by up to this much.
const SOFTER: f32 = 0.5;
/// The tones the box rings at when it is at its largest, how much it lifts each of them
/// in dB, and how wide each is in octaves.
const BOX_HZ: [f32; 3] = [110.0, 220.0, 420.0];
const BOX_DB: [f32; 3] = [10.0, 8.0, 6.0];
const BOX_WIDE: f32 = 0.3;

pub const AT: usize = 0;
pub const PICK: usize = 1;
pub const RING: usize = 2;
pub const DAMPING: usize = 3;
pub const STIFFNESS: usize = 4;
pub const BODY: usize = 5;
pub const KEY_UP: usize = 6;
pub const VOLUME: usize = 7;

pub const DAMPS: f32 = 0.0;
pub const RINGS_ON: f32 = 1.0;
const KEY_UPS: [Str; 2] = [Str::new("damps"), Str::new("rings on")];

#[derive(Default)]
struct Voice {
    note: u32,
    /// The key is still down.
    held: bool,
    /// Every note was told to stop: a hand is on the string, whatever the switch says.
    stopped: bool,
    /// Counts up with every note, so the oldest voice can be found.
    started: u32,
    sounding: bool,
    string: PluckedString,
    hz: f32,
    velocity: f32,
    place: Place,
    /// Falls from 1 to 0 while a voice is being cut.
    fade: f32,
    cut: bool,
}

/// A string that is plucked, worked out from a model of the string as it plays.
pub struct Plucked {
    rate: f32,
    voices: [Voice; VOICES],
    notes: u32,
    /// The box the strings are fixed to, for each side.
    body: [[Band; 3]; 2],
    gain: f32,
}

impl Module for Plucked {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.plucked", "Plucked string").outputs(&[Port::stereo("out")]).params(&[
            Param::new("pluck at", "", 0.02, 0.5, 0.2),
            Param::new("pick", "", 0.0, 1.0, 0.6),
            Param::new("ring", "ms", 100.0, 20_000.0, 4000.0).exponential(),
            Param::new("damping", "", 0.0, 1.0, 0.5),
            Param::new("stiffness", "", 0.0, 1.0, 0.0),
            Param::new("body", "", 0.0, 1.0, 0.4),
            Param::switch("key up", &KEY_UPS, 0),
            Param::new("volume", "dB", -60.0, 6.0, -12.0),
        ]);
    const HELP: Help = Help::new(
        "A string that is plucked. The sound is worked out from a model of the string as it plays, not from a recording. For guitars, harps, basses and the sounds in between. A note that is played harder is brighter as well as louder. Several notes can ring at once.",
        &[
            Str::new(
                "Where along the string it is plucked: 0.5 is the middle, which gives a round and hollow sound, and near 0 is by its end, which gives a thin and bright one. It is read when a note starts.",
            ),
            Str::new(
                "What plucks the string: from 0, the soft pad of a finger, to 1, a hard pick. It is read when a note starts.",
            ),
            Str::new(
                "How long a note rings before it has died away, at middle C. A higher note rings for less time and a lower one for more.",
            ),
            Str::new("How quickly the brightness of a note dies away. It is read when a note starts."),
            Str::new(
                "How stiff the string is. A stiff string has overtones that are sharp, and sounds more like a piano wire or a metal bar. It is read when a note starts.",
            ),
            Str::new(
                "The ring of the box the string is fixed to. At 0 there is no box. The further it is turned up, the larger the box and the lower it rings.",
            ),
            Str::new(
                "What letting go of the key does: it damps the string, as a hand would, or the string rings on to its end.",
            ),
            Str::new("How loud the module is."),
        ],
    );

    const LISTING: Listing = Listing::new(group::SYNTH);

    const PRESETS: &'static [Preset] = &[
        Preset::new(
            "Nylon guitar",
            &[
                Set::new(AT, 0.25),
                Set::new(PICK, 0.35),
                Set::new(RING, 3500.0),
                Set::new(DAMPING, 0.65),
                Set::new(BODY, 0.75),
            ],
        ),
        Preset::new(
            "Steel guitar",
            &[
                Set::new(AT, 0.15),
                Set::new(PICK, 0.8),
                Set::new(RING, 6000.0),
                Set::new(DAMPING, 0.35),
                Set::new(STIFFNESS, 0.04),
                Set::new(BODY, 0.8),
            ],
        ),
        Preset::new(
            "Harp",
            &[
                Set::new(AT, 0.4),
                Set::new(PICK, 0.3),
                Set::new(RING, 5000.0),
                Set::new(DAMPING, 0.5),
                Set::new(BODY, 0.3),
                Set::new(KEY_UP, RINGS_ON),
            ],
        ),
        Preset::new(
            "Bass guitar",
            &[
                Set::new(AT, 0.18),
                Set::new(PICK, 0.45),
                Set::new(RING, 7000.0),
                Set::new(DAMPING, 0.6),
                Set::new(STIFFNESS, 0.06),
                Set::new(BODY, 0.0),
            ],
        ),
        Preset::new(
            "Harpsichord",
            &[
                Set::new(AT, 0.08),
                Set::new(PICK, 1.0),
                Set::new(RING, 3000.0),
                Set::new(DAMPING, 0.2),
                Set::new(STIFFNESS, 0.03),
                Set::new(BODY, 0.6),
            ],
        ),
        Preset::new(
            "Koto",
            &[
                Set::new(AT, 0.07),
                Set::new(PICK, 0.9),
                Set::new(RING, 2500.0),
                Set::new(DAMPING, 0.45),
                Set::new(STIFFNESS, 0.02),
                Set::new(BODY, 0.9),
            ],
        ),
    ];

    fn new() -> Self {
        Self {
            rate: 48_000.0,
            voices: std::array::from_fn(|_| Voice::default()),
            notes: 0,
            body: [[Band::default(); 3]; 2],
            gain: 0.0,
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        for voice in &mut self.voices {
            *voice = Voice { string: PluckedString::new(self.rate, LOWEST_HZ), ..Voice::default() };
        }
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

        // The box. It is larger the further the setting is turned up, and it is all there
        // from early on. With the setting at 0 the bands change nothing.
        let amount = p.params[BODY].clamp(0.0, 1.0);
        let (size, share) = (4f32.powf(1.0 - amount), (amount * 2.5).min(1.0));
        for side in &mut self.body {
            for ((band, hz), db) in side.iter_mut().zip(BOX_HZ).zip(BOX_DB) {
                band.bell(hz * size, db * share, BOX_WIDE, self.rate);
            }
        }
        // The box makes the sound louder, so the whole is turned down by as much as it adds.
        let target = db_to_gain(p.params[VOLUME]) * db_to_gain(-4.0 * share);
        let glide = approach(20.0, self.rate);
        let [in_left, in_right] = &mut self.body;
        for (l, r) in left.iter_mut().zip(right) {
            self.gain += (target - self.gain) * glide;
            *l = in_left.iter_mut().fold(*l, |x, band| band.next(x)) * self.gain;
            *r = in_right.iter_mut().fold(*r, |x, band| band.next(x)) * self.gain;
        }
    }
}

impl Plucked {
    fn event(&mut self, e: &Event, params: &[f32]) {
        match e.kind {
            NOTE_ON => {
                self.notes += 1;
                // A free voice, or else the one that has been sounding longest.
                let voice = self.voices.iter_mut().min_by_key(|v| if v.sounding { v.started } else { 0 }).unwrap();
                voice.note = e.note;
                (voice.held, voice.stopped, voice.sounding) = (true, false, true);
                voice.started = self.notes;
                voice.hz = (e.pitch as f32).clamp(LOWEST_HZ, self.rate / 8.0);
                voice.velocity = e.velocity;
                voice.place = Place::default();
                (voice.fade, voice.cut) = (1.0, false);
                let pluck = Pluck {
                    at: params[AT],
                    pick: params[PICK] - SOFTER * (1.0 - e.velocity.clamp(0.0, 1.0)),
                    damping: params[DAMPING],
                    stiffness: params[STIFFNESS],
                };
                voice.string.pluck(voice.hz, 1.0, &pluck);
            }
            NOTE_OFF => self.voices.iter_mut().filter(|v| v.note == e.note).for_each(|v| v.held = false),
            ALL_NOTES_OFF => self.voices.iter_mut().for_each(|v| (v.held, v.stopped) = (false, true)),
            NOTE_CUT => self.voices.iter_mut().filter(|v| v.note == e.note).for_each(|v| v.cut = true),
            NOTE_VOLUME => {
                self.voices.iter_mut().filter(|v| v.held && v.note == e.note).for_each(|v| v.velocity = e.velocity)
            }
            NOTE_PAN => {
                self.voices.iter_mut().filter(|v| v.held && v.note == e.note).for_each(|v| v.place.move_to(e.velocity))
            }
            _ => {}
        }
    }

    /// Adds every sounding voice into the two sides.
    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32]) {
        let cut = 1.0 / (CUT_MS * 0.001 * self.rate);
        let pan = approach(PAN_MS, self.rate);
        for voice in self.voices.iter_mut().filter(|v| v.sounding) {
            let free = voice.held || params[KEY_UP] == RINGS_ON && !voice.stopped;
            // A higher string rings for less time.
            let rings = params[RING] * 0.001 * (MIDDLE_C / voice.hz).sqrt();
            voice.string.ring(if free { rings } else { rings.min(DAMPED_S) });
            for (left, right) in left.iter_mut().zip(right.iter_mut()) {
                if voice.cut {
                    voice.fade -= cut;
                }
                if voice.fade <= 0.0 || voice.string.quiet() {
                    voice.sounding = false;
                    break;
                }
                let sound = voice.string.frame() * voice.velocity * voice.fade;
                let sides = voice.place.next(pan);
                *left += sound * sides[0];
                *right += sound * sides[1];
            }
        }
    }
}
