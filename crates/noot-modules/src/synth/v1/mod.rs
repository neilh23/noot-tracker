use noot_dsp::{Envelope, Filter, LOW, Osc, Place, Shape, Wave, approach, db_to_gain, semitones};
use noot_module_api::*;

const VOICES: usize = 8;
/// A voice that is cut fades out over this long, so that it does not click.
const CUT_MS: f32 = 4.0;
/// The filter follows its envelope in steps of this many frames.
const FILTER_STEP: usize = 8;
/// A sounding note that is moved between left and right takes this long to get there.
const PAN_MS: f32 = 5.0;

pub const WAVE_1: usize = 0;
pub const WAVE_2: usize = 1;
pub const PITCH_2: usize = 2;
pub const FINE_2: usize = 3;
pub const MIX: usize = 4;
pub const CUTOFF: usize = 5;
pub const RESONANCE: usize = 6;
pub const FILTER_ENV: usize = 7;
pub const ATTACK: usize = 8;
pub const DECAY: usize = 9;
pub const SUSTAIN: usize = 10;
pub const RELEASE: usize = 11;
pub const FILTER_ATTACK: usize = 12;
pub const FILTER_DECAY: usize = 13;
pub const FILTER_SUSTAIN: usize = 14;
pub const FILTER_RELEASE: usize = 15;
pub const GLIDE: usize = 16;
pub const VOLUME: usize = 17;
pub const OCTAVE: usize = 18;

/// The position of the octave switch at which the synth plays the notes as they are.
pub const NO_OCTAVE: usize = 3;
const OCTAVES: [Str; 7] =
    [Str::new("-3"), Str::new("-2"), Str::new("-1"), Str::new("0"), Str::new("+1"), Str::new("+2"), Str::new("+3")];

const SQUARE: f32 = 1.0;
const TRIANGLE: f32 = 2.0;

const WAVES: [Str; 4] = [Str::new("saw"), Str::new("square"), Str::new("triangle"), Str::new("sine")];

#[derive(Clone, Copy, Default)]
struct Voice {
    note: u32,
    /// The key is still down.
    held: bool,
    /// Counts up with every note, so the oldest voice can be found.
    started: u32,
    pitch: f32,
    target: f32,
    velocity: f32,
    place: Place,
    oscs: [Osc; 2],
    filter: Filter,
    amp: Envelope,
    sweep: Envelope,
    /// Falls from 1 to 0 while a voice is being cut.
    fade: f32,
    cut: bool,
}

/// Two oscillators into a low-pass filter, with an envelope each for loudness and for the filter.
pub struct Synth {
    rate: f32,
    voices: [Voice; VOICES],
    notes: u32,
    last_pitch: f32,
    /// The volume as it is now. None until the first sound, so that it is not faded in.
    gain: Option<f32>,
}

/// The settings of the two envelopes: each is drawn as a shape, with its knobs under it.
const VOLUME_ENVELOPE: [u32; 4] = [ATTACK as u32, DECAY as u32, SUSTAIN as u32, RELEASE as u32];
const FILTER_ENVELOPE: [u32; 4] =
    [FILTER_ATTACK as u32, FILTER_DECAY as u32, FILTER_SUSTAIN as u32, FILTER_RELEASE as u32];

impl Module for Synth {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.synth", "Simple synth").outputs(&[Port::stereo("out")]).params(&[
            Param::switch("wave 1", &WAVES, 0),
            Param::switch("wave 2", &WAVES, 0),
            Param::new("pitch 2", "semitones", -24.0, 24.0, 0.0),
            Param::new("fine 2", "cents", -100.0, 100.0, 7.0),
            Param::new("mix", "", 0.0, 1.0, 0.5),
            Param::new("cutoff", "Hz", 20.0, 20_000.0, 2000.0).exponential(),
            Param::new("resonance", "", 0.0, 1.0, 0.2),
            Param::new("filter env", "octaves", -5.0, 5.0, 2.0),
            Param::new("attack", "ms", 0.5, 5000.0, 2.0).exponential(),
            Param::new("decay", "ms", 1.0, 5000.0, 200.0).exponential(),
            Param::new("sustain", "", 0.0, 1.0, 0.7),
            Param::new("release", "ms", 1.0, 10_000.0, 400.0).exponential(),
            Param::new("filter attack", "ms", 0.5, 5000.0, 2.0).exponential(),
            Param::new("filter decay", "ms", 1.0, 5000.0, 300.0).exponential(),
            Param::new("filter sustain", "", 0.0, 1.0, 0.3),
            Param::new("filter release", "ms", 1.0, 10_000.0, 150.0).exponential(),
            Param::new("glide", "ms", 0.0, 2000.0, 0.0),
            Param::new("volume", "dB", -60.0, 6.0, -12.0),
            Param::switch("octave", &OCTAVES, NO_OCTAVE),
        ]);
    const HELP: Help = Help::new(
        "Two oscillators into a low-pass filter, with one envelope for the volume and one for the filter. For basses, leads and pads.",
        &[
            Str::new("The shape of the first oscillator's wave."),
            Str::new("The shape of the second oscillator's wave."),
            Str::new("How far the second oscillator is tuned from the first, in semitones."),
            Str::new("Tunes the second oscillator a little more, in cents. A few cents make the sound thicker."),
            Str::new("The balance of the two oscillators: 0 is only the first, 1 only the second."),
            Str::new("Where the filter starts to take the high end away."),
            Str::new("How much the filter rings at its cutoff."),
            Str::new("How far the filter envelope moves the cutoff, in octaves. Below 0 it moves it down."),
            Str::new("How long a note takes to reach full volume."),
            Str::new("How long it then takes to fall to the sustain level."),
            Str::new("The level a held note settles at."),
            Str::new("How long a note takes to die away after its key is let go."),
            Str::new("How long the filter envelope takes to reach its top."),
            Str::new("How long the filter envelope then takes to fall to its sustain level."),
            Str::new("Where the filter envelope settles while a note is held."),
            Str::new("How long the filter envelope takes to fall back after the key is let go."),
            Str::new("How long the pitch takes to slide from one note to the next. 0 is no slide."),
            Str::new("How loud the module is."),
            Str::new("Moves the whole synth up or down by whole octaves."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::SYNTH);
    const PARTS: &'static [Part] = &[
        Part::group(
            "oscillators",
            &[WAVE_1 as u32, WAVE_2 as u32, OCTAVE as u32, PITCH_2 as u32, FINE_2 as u32, MIX as u32],
        ),
        Part::envelope("volume envelope", &VOLUME_ENVELOPE),
        Part::group("volume envelope", &VOLUME_ENVELOPE),
        Part::group("filter", &[CUTOFF as u32, RESONANCE as u32, FILTER_ENV as u32]),
        Part::envelope("filter envelope", &FILTER_ENVELOPE),
        Part::group("filter envelope", &FILTER_ENVELOPE),
    ];
    const PRESETS: &'static [Preset] = &[
        Preset::new(
            "Bass",
            &[
                Set::new(OCTAVE, NO_OCTAVE as f32 - 1.0),
                Set::new(WAVE_2, SQUARE),
                Set::new(FINE_2, 5.0),
                Set::new(MIX, 0.3),
                Set::new(CUTOFF, 400.0),
                Set::new(RESONANCE, 0.3),
                Set::new(FILTER_ENV, 2.5),
                Set::new(DECAY, 180.0),
                Set::new(SUSTAIN, 0.6),
                Set::new(RELEASE, 120.0),
                Set::new(FILTER_DECAY, 220.0),
                Set::new(FILTER_SUSTAIN, 0.2),
                Set::new(FILTER_RELEASE, 120.0),
                Set::new(VOLUME, -10.0),
            ],
        ),
        Preset::new(
            "Lead",
            &[
                Set::new(FINE_2, 9.0),
                Set::new(CUTOFF, 3000.0),
                Set::new(RESONANCE, 0.25),
                Set::new(FILTER_ENV, 1.5),
                Set::new(ATTACK, 4.0),
                Set::new(DECAY, 250.0),
                Set::new(SUSTAIN, 0.75),
                Set::new(RELEASE, 250.0),
                Set::new(FILTER_SUSTAIN, 0.5),
                Set::new(FILTER_RELEASE, 250.0),
                Set::new(GLIDE, 40.0),
            ],
        ),
        Preset::new(
            "Pad",
            &[
                Set::new(WAVE_2, TRIANGLE),
                Set::new(FINE_2, 12.0),
                Set::new(CUTOFF, 1200.0),
                Set::new(RESONANCE, 0.1),
                Set::new(FILTER_ENV, 1.5),
                Set::new(ATTACK, 600.0),
                Set::new(DECAY, 1200.0),
                Set::new(SUSTAIN, 0.8),
                Set::new(RELEASE, 1500.0),
                Set::new(FILTER_ATTACK, 900.0),
                Set::new(FILTER_DECAY, 2000.0),
                Set::new(FILTER_SUSTAIN, 0.6),
                Set::new(FILTER_RELEASE, 1500.0),
                Set::new(VOLUME, -14.0),
            ],
        ),
        Preset::new(
            "Pluck",
            &[
                Set::new(WAVE_2, SQUARE),
                Set::new(MIX, 0.4),
                Set::new(CUTOFF, 700.0),
                Set::new(RESONANCE, 0.35),
                Set::new(FILTER_ENV, 3.5),
                Set::new(ATTACK, 1.0),
                Set::new(DECAY, 220.0),
                Set::new(SUSTAIN, 0.0),
                Set::new(RELEASE, 220.0),
                Set::new(FILTER_ATTACK, 1.0),
                Set::new(FILTER_DECAY, 140.0),
                Set::new(FILTER_SUSTAIN, 0.0),
                Set::new(FILTER_RELEASE, 140.0),
            ],
        ),
    ];

    fn new() -> Self {
        Self { rate: 48_000.0, voices: [Voice::default(); VOICES], notes: 0, last_pitch: 0.0, gain: None }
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
            self.event(e, p.params[GLIDE] > 0.0);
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

impl Synth {
    fn event(&mut self, e: &Event, glide: bool) {
        match e.kind {
            NOTE_ON => {
                self.notes += 1;
                // A free voice, or else the one that has been sounding longest.
                let voice = self.voices.iter_mut().min_by_key(|v| if v.amp.idle() { 0 } else { v.started }).unwrap();
                let pitch = e.pitch as f32;
                voice.note = e.note;
                voice.held = true;
                voice.started = self.notes;
                voice.target = pitch;
                voice.pitch = if glide && self.last_pitch > 0.0 { self.last_pitch } else { pitch };
                voice.velocity = e.velocity;
                voice.place = Place::default();
                (voice.fade, voice.cut) = (1.0, false);
                voice.amp.on();
                voice.sweep.on();
                self.last_pitch = pitch;
            }
            NOTE_OFF | ALL_NOTES_OFF => {
                for voice in self.voices.iter_mut().filter(|v| v.held && (v.note == e.note || e.kind == ALL_NOTES_OFF))
                {
                    voice.held = false;
                    voice.amp.off();
                    voice.sweep.off();
                }
            }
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
        let rate = self.rate;
        let waves = [Wave::from_switch(params[WAVE_1]), Wave::from_switch(params[WAVE_2])];
        let second = semitones(params[PITCH_2] + params[FINE_2] / 100.0);
        let octave = 2f32.powi(params[OCTAVE].round() as i32 - NO_OCTAVE as i32);
        let mix = params[MIX];
        let amp = Shape::new(params[ATTACK], params[DECAY], params[SUSTAIN], params[RELEASE], rate);
        let sweep = Shape::new(
            params[FILTER_ATTACK],
            params[FILTER_DECAY],
            params[FILTER_SUSTAIN],
            params[FILTER_RELEASE],
            rate,
        );
        let glide = approach(params[GLIDE], rate);
        let cut = 1.0 / (CUT_MS * 0.001 * rate);
        let pan = approach(PAN_MS, rate);
        for voice in self.voices.iter_mut().filter(|v| !v.amp.idle()) {
            for (i, (left, right)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
                voice.pitch += (voice.target - voice.pitch) * glide;
                let step = voice.pitch * octave / rate;
                let raw = voice.oscs[0].next(waves[0], step) * (1.0 - mix)
                    + voice.oscs[1].next(waves[1], step * second) * mix;
                let swept = voice.sweep.next(&sweep);
                if i % FILTER_STEP == 0 {
                    let cutoff = params[CUTOFF] * 2f32.powf(params[FILTER_ENV] * swept);
                    voice.filter.set(cutoff.clamp(20.0, 20_000.0), params[RESONANCE], rate);
                }
                if voice.cut {
                    voice.fade -= cut;
                }
                if voice.fade <= 0.0 {
                    voice.amp = Envelope::default();
                    break;
                }
                let sound = voice.filter.next(raw)[LOW] * voice.amp.next(&amp) * voice.velocity * voice.fade;
                let sides = voice.place.next(pan);
                *left += sound * sides[0];
                *right += sound * sides[1];
            }
        }
    }
}
