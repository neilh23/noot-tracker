use noot_dsp::{Filter, LOW, Place, approach, between, db_to_gain};
use noot_module_api::*;

const VOICES: usize = 48;
/// The envelopes, the slow waves and the filter of a voice are worked out once for this
/// many frames. The level slides from one value to the next.
const STEP: usize = 32;
/// A voice that is cut fades out over this long, so that it does not click.
const CUT_MS: f32 = 4.0;
/// A sounding note that is moved between left and right takes this long to get there.
const PAN_MS: f32 = 5.0;
/// A voice whose volume has fallen this far, 100 dB, has ended.
const GONE: f32 = 1e-5;
/// A cutoff this high, in cents above 8.176 Hz, lets everything through.
const OPEN: f64 = 13_500.0;

pub const VOLUME: usize = 0;
pub const TRANSPOSE: usize = 1;
pub const TUNE: usize = 2;

#[derive(Clone, Copy, Default, PartialEq)]
enum Stage {
    #[default]
    Idle,
    Delay,
    Attack,
    Hold,
    /// Falling to the level it is held at, and then held there.
    Decay,
    Release,
}

/// One of the two envelopes of a voice: of its volume, or the one that sweeps its pitch and
/// its filter.
#[derive(Clone, Copy, Default)]
struct Envelope {
    stage: Stage,
    level: f32,
    /// How much of a delay or a hold is left, in seconds.
    left: f32,
}

impl Envelope {
    /// `times` are the eight numbers of the envelope in the zone.
    fn start(times: &[f64]) -> Self {
        // With no delay it comes up from the first step on.
        let left = times[zone::DELAY] as f32;
        Self { stage: if left > 0.0 { Stage::Delay } else { Stage::Attack }, level: 0.0, left }
    }

    fn off(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Release;
        }
    }

    /// Moves on by `dt` seconds and gives the level. `key` is the note that is played. The
    /// volume falls by a share of itself, 100 dB in the time that is set, and ends when it
    /// has fallen that far. The sweep falls evenly.
    fn next(&mut self, times: &[f64], key: f64, dt: f32, volume: bool) -> f32 {
        let fall = |level: f32, seconds: f64| match volume {
            true => level * 10f32.powf(-5.0 * dt / seconds as f32),
            false => level - dt / seconds as f32,
        };
        // A time in the zone is for the middle key: each key above it is shorter by so many
        // cents, and each key below it longer.
        let for_key = |seconds: f64, cents: f64| seconds * 2f64.powf((60.0 - key) * cents / 1200.0);
        match self.stage {
            Stage::Idle => {}
            Stage::Delay | Stage::Hold => {
                self.left -= dt;
                if self.left <= 0.0 {
                    self.stage = if self.stage == Stage::Delay { Stage::Attack } else { Stage::Decay };
                }
            }
            Stage::Attack => {
                self.level += dt / times[zone::ATTACK] as f32;
                if self.level >= 1.0 {
                    (self.level, self.stage) = (1.0, Stage::Hold);
                    self.left = for_key(times[zone::HOLD], times[zone::KEY_TO_HOLD]) as f32;
                }
            }
            Stage::Decay => {
                let decay = for_key(times[zone::DECAY], times[zone::KEY_TO_DECAY]);
                self.level = fall(self.level, decay).max(times[zone::SUSTAIN] as f32);
            }
            Stage::Release => self.level = fall(self.level, times[zone::RELEASE]).max(0.0),
        }
        if volume && self.level < GONE && matches!(self.stage, Stage::Decay | Stage::Release) {
            self.stage = Stage::Idle;
        }
        self.level
    }
}

/// The next value of a slow wave of a voice, from -1 to 1: a triangle that starts at 0 and
/// rises. It stays at 0 until it has started.
fn slow(phase: &mut f32, started: bool, hz: f64, dt: f32) -> f64 {
    if !started {
        return 0.0;
    }
    *phase = (*phase + hz as f32 * dt).fract();
    (1.0 - 4.0 * ((*phase + 0.25).fract() - 0.5).abs()) as f64
}

#[derive(Clone, Copy, Default)]
struct Voice {
    note: u32,
    held: bool,
    started: u32,
    /// Which zone of the instrument it plays, and the class of that zone: see `zone::EXCLUSIVE`.
    zone: usize,
    class: f64,
    /// The note it plays.
    key: f64,
    /// Where it has got to in the sample, in frames.
    at: f64,
    /// Frames of the sample for each frame played: as the note began, and as it is bent now.
    speed: f64,
    bent: f64,
    velocity: f32,
    volume: Envelope,
    sweep: Envelope,
    /// Seconds since the note began.
    age: f32,
    /// Where the vibrato and the other slow wave are in their cycles.
    vibrato: f32,
    lfo: f32,
    filter: Filter,
    filtered: bool,
    /// How loud it is now, the level it slides to, and how many frames it has to get there.
    level: f32,
    to: f32,
    left: usize,
    place: Place,
    fade: f32,
    cut: bool,
}

impl Voice {
    /// Works out the next step of the voice: its envelopes and slow waves, and from them
    /// its pitch, its filter and the level it slides to.
    fn step(&mut self, z: &[f64], bend: f64, dt: f32, master: f32, rate: f32) {
        let volume = self.volume.next(&z[zone::VOLUME..], self.key, dt, true);
        let sweep = self.sweep.next(&z[zone::SWEEP..], self.key, dt, false) as f64;
        self.age += dt;
        let vibrato = slow(&mut self.vibrato, self.age >= z[zone::VIBRATO_DELAY] as f32, z[zone::VIBRATO_RATE], dt);
        let lfo = slow(&mut self.lfo, self.age >= z[zone::LFO_DELAY] as f32, z[zone::LFO_RATE], dt);
        let cents =
            bend + sweep * z[zone::SWEEP_TO_PITCH] + vibrato * z[zone::VIBRATO_TO_PITCH] + lfo * z[zone::LFO_TO_PITCH];
        self.bent = self.speed * 2f64.powf(cents / 1200.0);
        // A soft note is duller as well as quieter: up to two octaves come off the cutoff.
        let cutoff = z[zone::CUTOFF] + sweep * z[zone::SWEEP_TO_CUTOFF] + lfo * z[zone::LFO_TO_CUTOFF]
            - 2400.0 * (1.0 - self.velocity as f64);
        self.filtered = cutoff < OPEN || z[zone::RESONANCE] > 0.0;
        if self.filtered {
            // The zone says how far the filter lifts the sound at the cutoff, in dB. With
            // none it is as flat as a filter of this kind can be.
            let q = 10f32.powf((z[zone::RESONANCE] as f32 - 3.01) / 20.0);
            let hz = 8.176 * 2f64.powf(cutoff.min(OPEN) / 1200.0);
            self.filter.set(hz as f32, (2.0 - 1.0 / q) / 1.9, rate);
        }
        let swell = 10f32.powf((lfo * z[zone::LFO_TO_VOLUME]) as f32 / 20.0);
        self.to = volume * self.velocity * self.velocity * z[zone::GAIN] as f32 * swell * master;
        self.left = STEP;
    }
}

/// Plays an instrument of a SoundFont file. The program reads the file: the module is given
/// the sound of the instrument as one sample, and its zones.
pub struct Sf2 {
    rate: f64,
    voices: [Voice; VOICES],
    notes: u32,
}

impl Module for Sf2 {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.sf2", "SF2 player")
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("volume", "dB", -60.0, 6.0, -6.0),
            Param::new("pitch", "semitones", -24.0, 24.0, 0.0),
            Param::new("fine", "cents", -100.0, 100.0, 0.0),
        ])
        .sample_slots(1);
    const HELP: Help = Help::new(
        "Plays an instrument of a SoundFont file (.sf2). The instruments of the file are listed by name in the panel of the module, and one is chosen. Each note plays the recorded sounds the file has for that note and velocity, with the envelopes, the filter and the vibrato that the file sets.",
        &[
            Str::new("How loud the module is."),
            Str::new("How many semitones every note is moved up or down."),
            Str::new("How far every note is moved up or down in cents: hundredths of a semitone."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::SAMPLE_BASED);

    fn new() -> Self {
        Self { rate: 48_000.0, voices: [Voice::default(); VOICES], notes: 0 }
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
            self.event(e, &p.samples);
            from = to;
        }
        self.render(&mut left[from..], &mut right[from..], p.params, &p.samples);
    }
}

impl Sf2 {
    fn event(&mut self, e: &Event, samples: &Samples) {
        match e.kind {
            NOTE_ON => {
                let Some(sample) = samples.slot(0) else { return };
                let key = e.step.clamp(0, 127) as f64;
                let velocity = (e.velocity.clamp(0.0, 1.0) * 127.0).round() as f64;
                let before = self.notes;
                for (number, z) in sample.zones().enumerate() {
                    let plays = (z[zone::KEY_LOW]..=z[zone::KEY_HIGH]).contains(&key)
                        && (z[zone::VELOCITY_LOW]..=z[zone::VELOCITY_HIGH]).contains(&velocity)
                        && z[zone::START] >= 0.0
                        && z[zone::START] + 1.0 < z[zone::END]
                        && z[zone::END] <= sample.frames as f64;
                    if !plays {
                        continue;
                    }
                    let class = z[zone::EXCLUSIVE];
                    if class > 0.0 {
                        // The other zones of this note stay: the two sides of a hi-hat in
                        // stereo are two zones of one class.
                        let same =
                            |v: &&mut Voice| v.volume.stage != Stage::Idle && v.class == class && v.started <= before;
                        self.voices.iter_mut().filter(same).for_each(|v| v.cut = true);
                    }
                    // The key the zone plays as, and how far the pitch of the note is from
                    // the usual pitch of its key: that is the tuning of the project.
                    let fixed = z[zone::FIXED_KEY] >= 0.0;
                    let played = if fixed { z[zone::FIXED_KEY] } else { e.step as f64 };
                    let usual = 440.0 * 2f64.powf((e.step as f64 - 69.0) / 12.0);
                    let off_usual = if fixed || e.pitch <= 0.0 { 0.0 } else { 1200.0 * (e.pitch / usual).log2() };
                    let cents = (played - z[zone::ROOT]) * z[zone::SCALE] + z[zone::TUNE] + off_usual;
                    let hit = z[zone::FIXED_VELOCITY];
                    self.notes += 1;
                    let oldest = |v: &&mut Voice| if v.volume.stage == Stage::Idle { 0 } else { v.started };
                    let voice = self.voices.iter_mut().min_by_key(oldest).unwrap();
                    *voice = Voice {
                        note: e.note,
                        held: true,
                        started: self.notes,
                        zone: number,
                        class,
                        key: played,
                        at: z[zone::START],
                        speed: z[zone::RATE] / self.rate * 2f64.powf(cents / 1200.0),
                        velocity: if hit >= 0.0 { hit as f32 / 127.0 } else { e.velocity },
                        volume: Envelope::start(&z[zone::VOLUME..]),
                        sweep: Envelope::start(&z[zone::SWEEP..]),
                        fade: 1.0,
                        ..Voice::default()
                    };
                }
            }
            NOTE_OFF | ALL_NOTES_OFF => {
                let all = e.kind == ALL_NOTES_OFF;
                for voice in self.voices.iter_mut().filter(|v| v.held && (all || v.note == e.note)) {
                    voice.held = false;
                    voice.volume.off();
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

    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32], samples: &Samples) {
        let Some(sample) = samples.slot(0) else {
            self.voices.iter_mut().for_each(|v| v.volume.stage = Stage::Idle);
            return;
        };
        let (sound, rate) = (sample.channel(0), self.rate as f32);
        let master = db_to_gain(params[VOLUME]);
        let bend = params[TRANSPOSE] as f64 * 100.0 + params[TUNE] as f64;
        let dt = STEP as f32 / rate;
        let cut = 1.0 / (CUT_MS * 0.001 * rate);
        let pan = approach(PAN_MS, rate);
        for voice in self.voices.iter_mut().filter(|v| v.volume.stage != Stage::Idle) {
            // The instrument may have been changed for another since the note began.
            let still = |z: &&[f64]| {
                z[zone::START] >= 0.0
                    && z[zone::START] + 1.0 < z[zone::END]
                    && z[zone::END] <= sample.frames as f64
                    && (z[zone::START]..z[zone::END]).contains(&voice.at)
            };
            let Some(z) = sample.zone(voice.zone).filter(still) else {
                voice.volume.stage = Stage::Idle;
                continue;
            };
            let (start, end) = (z[zone::START] as i64, z[zone::END] as i64);
            let (from, to) = (z[zone::LOOP_START] as i64, z[zone::LOOP_END] as i64);
            // Where the zone is between left and right. In the middle each side has 0.7 of it.
            let angle = (z[zone::PAN] as f32 + 1.0) * std::f32::consts::FRAC_PI_4;
            let of_zone = [angle.cos(), angle.sin()];
            let round = z[zone::LOOP] == zone::LOOPS || z[zone::LOOP] == zone::LOOPS_WHILE_HELD && voice.held;
            for i in 0..left.len() {
                if voice.left == 0 {
                    voice.step(z, bend, dt, master, rate);
                }
                if voice.volume.stage == Stage::Idle {
                    break;
                }
                if voice.cut {
                    voice.fade -= cut;
                }
                if voice.fade <= 0.0 {
                    voice.volume.stage = Stage::Idle;
                    break;
                }
                // The four frames around the place. After the end of the loop comes its
                // start again. At the ends of the zone the last frame is held.
                let (whole, part) = (voice.at as i64, voice.at.fract() as f32);
                let around = [-1, 0, 1, 2].map(|d| {
                    let j = whole + d;
                    let j = if round && j >= to { from + j - to } else { j };
                    sound[j.clamp(start, end - 1) as usize]
                });
                let heard = between(around, part);
                let heard = if voice.filtered { voice.filter.next(heard)[LOW] } else { heard };
                voice.level += (voice.to - voice.level) / voice.left as f32;
                voice.left -= 1;
                let sides = voice.place.next(pan);
                let heard = heard * voice.level * voice.fade;
                left[i] += heard * of_zone[0] * sides[0];
                right[i] += heard * of_zone[1] * sides[1];
                voice.at += voice.bent;
                if round && voice.at >= to as f64 {
                    voice.at = from as f64 + (voice.at - to as f64) % (to - from) as f64;
                } else if voice.at >= end as f64 {
                    voice.volume.stage = Stage::Idle;
                    break;
                }
            }
        }
    }
}
