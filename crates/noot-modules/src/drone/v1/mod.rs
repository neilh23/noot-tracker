//! A drone: a sound that is held for a long time and changes slowly. A note is eight tones.
//! Each tone is a pair of sines a little apart, so it swells and fades. Under them is a low
//! tone, and over them noise at the pitches of the tones. Four directions steer all of it,
//! and two of them are a place on a map that the sound moves about in by itself.

use noot_dsp::{Filter, LOW, approach, between, db_to_gain};
use noot_module_api::map::{BETWEEN, CIRCLE, WANDER};
use noot_module_api::*;
use std::f32::consts::{FRAC_PI_4, PI, TAU};

const NOTES: usize = tones::NOTES;
pub const TONES: usize = 8;
/// What moves slowly is worked out anew every so many frames, and what is heard goes there
/// in a straight line.
const EVERY: usize = 32;
/// A level that jumps is all but at its new place after this long, so that nothing clicks.
const SETTLES_MS: f32 = 50.0;
/// A note that is cut fades out over this long.
const CUT_MS: f32 = 20.0;
/// How loud the tones of one note are together, before the volume.
const BASE: f32 = 0.3;
/// The sum of the notes is left as it is up to this level, and bent over above it, so that
/// it never gets to 1.
const KNEE: f32 = 0.5;

/// The pitch of each tone as so many times the pitch of the note, at seven places from no
/// tension to the most: one note in octaves, fifths, the overtones of the note, a minor
/// chord, a chord with a tritone and a minor second, eight tones a quarter of a tone apart,
/// and the overtones of a metal bar with the same an octave and two octaves lower. Between two
/// places each tone slides in a straight line of pitch.
pub const STACKS: [[f32; TONES]; 7] = [
    [0.5, 1.0, 1.0, 2.0, 2.0, 4.0, 4.0, 8.0],
    [0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0],
    [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0],
    [1.0, 1.2, 1.5, 2.0, 2.4, 3.0, 4.0, 4.8],
    [1.0, 16.0 / 15.0, 45.0 / 32.0, 1.5, 2.0, 32.0 / 15.0, 45.0 / 16.0, 4.0],
    [1.0, 1.029, 1.059, 1.091, 1.122, 1.155, 1.189, 1.224],
    [1.0, 1.378, 2.233, 2.702, 2.756, 4.467, 5.404, 8.933],
];
/// Where each tone is from -1 to 1 in what is spread over the eight: the gaps of the pairs
/// and the rates of the slow lines.
const SPREADS: [f32; TONES] = [-1.0, 0.43, -0.71, 1.0, -0.14, 0.71, -0.43, 0.14];
/// Where each tone is between left and right with the width at its most.
const PLACES: [f32; TONES] = [-0.1, 0.1, -0.35, 0.35, -0.6, 0.6, -0.9, 0.9];

/// Tension: with the most, the gaps of the eight pairs are spread this many octaves to each
/// side of the beat setting.
const GAPS_SPREAD: f32 = 2.0;
/// Light: with none, a tone is this many times quieter for each time its pitch doubles, as a
/// power of two (2 is 12 dB). With all of it the tones are equal.
const DARKEST: f32 = 2.0;
/// Light: how many octaves over the note the low-pass filter is, with no light and with all.
const FILTER: [f32; 2] = [1.0, 7.0];
/// Light: the low tone as a share of the eight tones with no light, and how many dB it
/// falls to with all of it.
const LOW_TONE: f32 = 0.5;
const LOW_TONE_FALLS_DB: f32 = 24.0;
/// Light: the noise starts here and is this loud beside a tone with all of it. Each band
/// of the noise is this narrow: its pitch over its width.
const NOISE_FROM: f32 = 0.4;
const NOISE: f32 = 0.35;
const NARROW: f32 = 30.0;
/// Unrest: with the most, the pitch of a tone drifts this far to each side, in cents, its
/// level swells all the way down, its place between left and right moves this far, and the
/// rates of the eight are spread this many octaves to each side of the motion setting.
const DRIFT_CENTS: f32 = 50.0;
const PLACE_DRIFTS: f32 = 0.5;
const RATES_SPREAD: f32 = 2.0;
/// Grit: with the most, how far the next tone and the tone itself bend the phase of a tone,
/// in radians, and how far the wave is driven into the fold.
const CROSS: f32 = 2.0;
const FEEDBACK: f32 = 0.8;
const FOLD: f32 = 1.5 * PI;
/// The endless slide: the tones are kept inside so many octaves, from so many octaves under
/// the note.
const WINDOW: f32 = 4.0;
const LOWEST: f32 = -1.0;
/// The slow line of the traveller has a new aim so many times in one cycle, and "between"
/// is this steep: how fast it crosses from one place to the other.
const AIMS: f64 = 2.0;
const STEEP: f32 = 4.0;

pub const TENSION: usize = 0;
pub const LIGHT: usize = 1;
pub const UNREST: usize = 2;
pub const GRIT: usize = 3;
pub const FAR_TENSION: usize = 4;
pub const FAR_LIGHT: usize = 5;
pub const PATH: usize = 6;
pub const REACH: usize = 7;
pub const CYCLE: usize = 8;
pub const TRAVEL: usize = 9;
pub const BEAT: usize = 10;
pub const MOTION: usize = 11;
pub const FADE_IN: usize = 12;
pub const FADE_OUT: usize = 13;
pub const GLIDE: usize = 14;
pub const SLIDE_TIME: usize = 15;
pub const SLIDES: usize = 16;
pub const WIDTH: usize = 17;
pub const VOLUME: usize = 18;

pub const NO_SLIDE: f32 = 0.0;
pub const DOWN: f32 = 1.0;
pub const UP: f32 = 2.0;
const PATHS: [Str; 4] = [Str::new("still"), Str::new("circle"), Str::new("wander"), Str::new("between")];
const DIRECTIONS: [Str; 3] = [Str::new("off"), Str::new("down"), Str::new("up")];

/// The effect command that makes a note slide from the note before it.
pub const SLIDE: char = effect::SLIDE;

/// A number from -1 to 1 that nothing can tell from chance, and that is the same each time
/// for the same `seed` and `turn`.
fn chance(seed: u32, turn: i64) -> f32 {
    let mut x = seed.wrapping_mul(0x85eb_ca6b) ^ (turn as u32).wrapping_mul(0x9e37_79b9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x as i32 as f32 / i32::MAX as f32
}

/// A slow line that goes smoothly through a new chance number at each whole `at`. It is
/// read from the place and keeps nothing, so it is the same each time at the same place.
fn line(at: f64, aim: impl Fn(i64) -> f32) -> f32 {
    let whole = at.floor();
    let turn = whole as i64;
    between([aim(turn - 1), aim(turn), aim(turn + 1), aim(turn + 2)], (at - whole) as f32)
}

fn wander(seed: u32, at: f64) -> f32 {
    line(at, |turn| chance(seed, turn))
}

/// The gap of each of the eight pairs, in Hz, round the beat setting.
fn gaps(beat: f32, tension: f32) -> [f32; TONES] {
    SPREADS.map(|spread| beat * (spread * GAPS_SPREAD * tension).exp2())
}

/// The rate of the slow lines of each of the eight tones, in Hz, round the motion setting.
fn motions(motion: f32, unrest: f32) -> [f32; TONES] {
    std::array::from_fn(|k| motion * (SPREADS[(k + 3) % TONES] * RATES_SPREAD * unrest).exp2())
}

/// Which way the endless slide goes: -1 is down and 1 is up.
fn direction(params: &[f32]) -> f64 {
    let way = params[SLIDES].round();
    if way == DOWN {
        -1.0
    } else if way == UP {
        1.0
    } else {
        0.0
    }
}

/// The sum of the notes on its way out: as it is up to the knee, and bent over above it.
fn limited(x: f32) -> f32 {
    let over = x.abs() - KNEE;
    if over <= 0.0 { x } else { (KNEE + (1.0 - KNEE) * (over / (1.0 - KNEE)).tanh()).copysign(x) }
}

/// A wave from -1 to 1 driven into a fold: left as it is with no drive, a little rounder
/// with some, and with more turned back on itself, which adds overtones.
fn folded(x: f32, drive: f32) -> f32 {
    if drive < 0.001 { x } else { (drive * x).sin() / drive.min(1.0) }
}

#[derive(Clone, Copy, Default)]
struct Tone {
    /// Where the tone is in its turn, how far a frame moves it, and what a frame adds to that.
    turn: f64,
    step: f64,
    step_by: f64,
    /// The two sines of the pair are one sine that swells: where the swell is in its turn,
    /// what it is now and what a frame adds.
    swells: f64,
    beat: f32,
    beat_by: f32,
    /// How loud it is at the left and at the right: where that goes to, what it is now and
    /// what a frame adds.
    wanted: [f32; 2],
    sides: [f32; 2],
    sides_by: [f32; 2],
    /// What it gave last, which bends the tone before it and itself.
    out: f32,
    /// The band of noise at its pitch: what it kept of the last two frames, how it rings and
    /// how much noise it lets in.
    wind: [f32; 2],
    rings: [f32; 2],
    lets_in: f32,
    /// Its pitch and its level as they are shown.
    hz: f32,
    level: f32,
}

#[derive(Clone, Copy, Default)]
struct Voice {
    note: u32,
    /// The key is still down.
    held: bool,
    sounding: bool,
    cut: bool,
    /// Nothing of it has sounded yet, so it starts where it is to be with no slide there.
    new: bool,
    /// Counts up with every note, so that the last and the oldest can be found.
    started: u32,
    /// What its slow lines are made from: the same for the same note.
    seed: u32,
    /// The pitch of its note in octaves over 1 Hz, where that glides to, and how many beats
    /// the glide still takes.
    pitch: f32,
    to: f32,
    glides: f32,
    velocity: f32,
    /// Where it is between left and right, if a pattern moves it.
    pan: f32,
    /// How far it has faded in, from 0 to 1, and how loud that makes it: where that goes to,
    /// what it is now and what a frame adds.
    faded: f32,
    level: f32,
    gain: f32,
    gain_by: f32,
    tones: [Tone; TONES],
    /// The low tone, an octave under the note: as a tone, with no pair.
    low: Tone,
    /// How loud the noise is beside a tone, what a frame adds, where the noise is, and what
    /// it was in the last two frames.
    air: f32,
    air_by: f32,
    noise: u32,
    hiss: [f32; 2],
    filters: [Filter; 2],
    cutoff: f32,
}

/// What every sounding note is given when the slow things are worked out anew.
struct Now {
    rate: f32,
    seconds: f32,
    beats: f32,
    settles: f32,
    /// Where each tone is, in octaves over the note, and how loud before its swell.
    octaves: [f32; TONES],
    levels: [f32; TONES],
    /// Where each tone is along its slow lines, and the gap of its pair in Hz.
    lines: [f64; TONES],
    gaps: [f32; TONES],
    unrest: f32,
    /// The low-pass filter in octaves over the note, the low tone and the noise.
    filter: f32,
    low_tone: f32,
    air: f32,
    width: f32,
    fade_in: f32,
    fade_out: f32,
}

impl Voice {
    /// A voice that starts from silence for the note at `step`.
    fn starts(step: i32) -> Self {
        let seed = (step as u32).wrapping_mul(101).wrapping_add(1);
        let mut voice = Self { seed, noise: seed | 1, new: true, ..Self::default() };
        for (k, tone) in voice.tones.iter_mut().enumerate() {
            tone.turn = 0.5 + 0.5 * chance(seed.wrapping_add(3), k as i64) as f64;
            // Each tone starts a quarter of a swell after the one before. Two tones at one
            // pitch are then as loud together as two tones apart, whatever else they do.
            tone.swells = (k % 4) as f64 / 4.0;
        }
        voice
    }

    /// Works out anew what moves slowly. False once the voice has faded out.
    fn tick(&mut self, now: &Now) -> bool {
        if self.cut {
            self.faded -= now.seconds / (CUT_MS * 0.001);
        } else if self.held {
            self.faded += now.beats / now.fade_in;
        } else {
            self.faded -= now.beats / now.fade_out;
        }
        self.faded = self.faded.clamp(0.0, 1.0);
        self.level += (self.faded * self.faded * self.velocity - self.level) * now.settles;
        if (self.cut || !self.held) && self.faded == 0.0 && self.level < 1e-4 {
            return false;
        }
        self.gain_by = (self.level - self.gain) / EVERY as f32;
        let share = if self.glides <= now.beats { 1.0 } else { now.beats / self.glides };
        self.pitch += (self.to - self.pitch) * share;
        self.glides = (self.glides - now.beats).max(0.0);

        // The eight tones together are as loud whatever each of them does.
        let seed = |k: usize, of: u32| self.seed.wrapping_add(k as u32 * 4 + of);
        let down = |by: f32| 1.0 - now.unrest * (0.5 + 0.5 * by).clamp(0.0, 1.0);
        let loud: [f32; TONES] = std::array::from_fn(|k| now.levels[k] * down(wander(seed(k, 1), now.lines[k])));
        let evens = 1.0 / loud.iter().map(|level| level * level).sum::<f32>().max(1e-12).sqrt();
        let (new, pan) = (self.new, self.pan);
        let to_sides = |level: f32, place: f32| {
            let angle = (place.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
            [level * angle.cos(), level * angle.sin()]
        };
        for (k, tone) in self.tones.iter_mut().enumerate() {
            let drift = now.unrest * DRIFT_CENTS / 1200.0 * wander(seed(k, 0), now.lines[k]);
            tone.hz = (self.pitch + now.octaves[k] + drift).exp2();
            tone.level = if tone.hz < 0.45 * now.rate { loud[k] * evens } else { 0.0 };
            let drifts = now.unrest * PLACE_DRIFTS * wander(seed(k, 2), 0.5 * now.lines[k]);
            let wanted = to_sides(BASE * tone.level, (PLACES[k] + drifts) * now.width + pan);
            tone.swells = (tone.swells + 0.5 * (now.seconds * now.gaps[k]) as f64).fract();
            let beat = (TAU * tone.swells as f32).cos();
            let step = (tone.hz / now.rate) as f64;
            if new {
                (tone.step, tone.beat, tone.wanted, tone.sides) = (step, beat, wanted, wanted);
            }
            for side in 0..2 {
                tone.wanted[side] += (wanted[side] - tone.wanted[side]) * now.settles;
                tone.sides_by[side] = (tone.wanted[side] - tone.sides[side]) / EVERY as f32;
            }
            tone.step_by = (step - tone.step) / EVERY as f64;
            tone.beat_by = (beat - tone.beat) / EVERY as f32;
            if now.air > 0.0 {
                // A filter that rings at the pitch of the tone and lets nothing through far
                // from it. What it lets in is set so that noise comes out of it as loud as
                // a tone, whatever the pitch.
                let keeps = (-PI * tone.hz / (NARROW * now.rate)).exp();
                tone.rings = [2.0 * keeps * (TAU * tone.hz / now.rate).cos(), keeps * keeps];
                tone.lets_in = 0.5 * (1.0 - keeps * keeps) * (3.0 / (1.0 - keeps)).sqrt();
            }
        }

        let low = &mut self.low;
        low.hz = (self.pitch - 1.0).exp2();
        low.level = now.low_tone * (1.0 - 0.5 * (1.0 - down(wander(seed(TONES, 1), now.lines[0]))));
        let (wanted, step) = (to_sides(BASE * low.level, pan), (low.hz / now.rate) as f64);
        if new {
            (low.step, low.wanted, low.sides) = (step, wanted, wanted);
        }
        for side in 0..2 {
            low.wanted[side] += (wanted[side] - low.wanted[side]) * now.settles;
            low.sides_by[side] = (low.wanted[side] - low.sides[side]) / EVERY as f32;
        }
        low.step_by = (step - low.step) / EVERY as f64;

        if new {
            self.air = now.air;
        }
        self.air_by = (now.air - self.air) / EVERY as f32;
        self.cutoff = (self.pitch + now.filter).exp2().min(0.45 * now.rate);
        for filter in &mut self.filters {
            filter.set(self.cutoff, 0.3, now.rate);
        }
        self.new = false;
        true
    }

    /// One frame of the voice: the left and the right. `bends` is how far the next tone and
    /// the tone itself bend a tone, and how far the wave is driven into the fold.
    fn next(&mut self, [cross, feedback, fold]: [f32; 3]) -> [f32; 2] {
        self.air += self.air_by;
        let windy = self.air > 1e-5;
        if windy {
            self.noise ^= self.noise << 13;
            self.noise ^= self.noise >> 17;
            self.noise ^= self.noise << 5;
        }
        let noise = self.noise as i32 as f32 / i32::MAX as f32;
        let rush = noise - self.hiss[1];
        self.hiss = [noise, self.hiss[0]];
        let mut sum = [0.0; 2];
        for k in 0..TONES {
            let bends = cross * self.tones[(k + 1) % TONES].out + feedback * self.tones[k].out;
            let tone = &mut self.tones[k];
            tone.step += tone.step_by;
            tone.turn += tone.step;
            if tone.turn >= 1.0 {
                tone.turn -= 1.0;
            }
            tone.beat += tone.beat_by;
            tone.out = folded((TAU * tone.turn as f32 + bends).sin() * tone.beat, fold);
            let mut sound = tone.out;
            if windy {
                let wind = tone.lets_in * rush + tone.rings[0] * tone.wind[0] - tone.rings[1] * tone.wind[1];
                tone.wind = [wind, tone.wind[0]];
                sound += self.air * wind;
            }
            for side in 0..2 {
                tone.sides[side] += tone.sides_by[side];
                sum[side] += sound * tone.sides[side];
            }
        }
        let low = &mut self.low;
        low.step += low.step_by;
        low.turn += low.step;
        if low.turn >= 1.0 {
            low.turn -= 1.0;
        }
        let sound = (TAU * low.turn as f32).sin();
        self.gain += self.gain_by;
        for side in 0..2 {
            low.sides[side] += low.sides_by[side];
            sum[side] = self.filters[side].next(sum[side] + sound * low.sides[side])[LOW] * self.gain;
        }
        sum
    }
}

pub struct Drone {
    rate: f32,
    tempo: f64,
    voices: [Voice; NOTES],
    notes: u32,
    /// The next note slides from the one before it.
    slides: bool,
    /// How many frames are left before the slow things are worked out anew.
    waits: usize,
    /// The octaves of `STACKS`.
    octaves: [[f32; TONES]; 7],
    /// The tension, the light, the far tension, the far light, the unrest and the grit: as
    /// they are now, as they are set, and how many beats it still takes to get there.
    placed: bool,
    now: [f32; 6],
    to: [f32; 6],
    travels: f32,
    /// How many turns the traveller has made, how many octaves the endless slide has gone,
    /// and where each tone is along its slow lines. They are set from the place in the song
    /// when it starts, so that a song sounds the same each time it is played from a place.
    /// A song that loops or jumps while it plays leaves them: the drone goes on changing.
    played: bool,
    round: f64,
    slid: f64,
    lines: [f64; TONES],
    /// Where the sound is on the map now.
    place: [f32; 2],
    bends: [f32; 3],
    gaps: [f32; TONES],
    motions: [f32; TONES],
    gain: f32,
}

impl Drone {
    /// Works out anew what moves slowly.
    fn tick(&mut self, params: &[f32]) {
        let seconds = EVERY as f32 / self.rate;
        let beats = seconds * self.tempo as f32 / 60.0;
        let wanted = [TENSION, LIGHT, FAR_TENSION, FAR_LIGHT, UNREST, GRIT].map(|param| params[param].clamp(0.0, 1.0));
        // With no note sounding there is nothing to move slowly: the next note starts there.
        if !self.placed || self.voices.iter().all(|voice| !voice.sounding) {
            (self.now, self.placed) = (wanted, true);
        }
        if wanted != self.to {
            (self.to, self.travels) = (wanted, params[TRAVEL]);
        }
        let share = if self.travels <= beats { 1.0 } else { beats / self.travels };
        for (now, to) in self.now.iter_mut().zip(self.to) {
            *now += (to - *now) * share;
        }
        self.travels = (self.travels - beats).max(0.0);
        let [.., unrest, grit] = self.now;

        self.round += beats as f64 / params[CYCLE].max(1.0) as f64;
        self.place = self.traveller(params);
        let [tension, light] = self.place;
        let at = tension * (STACKS.len() - 1) as f32;
        let lower = (at as usize).min(STACKS.len() - 2);
        let along = at - lower as f32;
        // The sound stays a while at each of the seven places.
        let along = along * along * (3.0 - 2.0 * along);
        let slides = direction(params);
        self.slid += slides * beats as f64 / params[SLIDE_TIME].max(1.0) as f64;
        let slid = self.slid.rem_euclid(WINDOW as f64) as f32;
        let tilt = DARKEST * (1.0 - light);
        (self.gaps, self.motions) = (gaps(params[BEAT], tension), motions(params[MOTION], unrest));
        let (mut octaves, mut levels) = ([0.0; TONES], [0.0; TONES]);
        for k in 0..TONES {
            let plain = self.octaves[lower][k] + (self.octaves[lower + 1][k] - self.octaves[lower][k]) * along;
            // In the endless slide the tones are an octave apart from each other, so that
            // one comes in at one end as another leaves at the other, and a tone is silent
            // at the ends.
            let (over, bell) = if slides == 0.0 {
                (plain, 1.0)
            } else {
                let across = ((plain + (k % WINDOW as usize) as f32 + slid - LOWEST) / WINDOW).rem_euclid(1.0);
                (LOWEST + across * WINDOW, (PI * across).sin())
            };
            (octaves[k], levels[k]) = (over, (-tilt * over).exp2() * bell);
            self.lines[k] += (seconds * self.motions[k]) as f64;
        }
        self.bends = [CROSS * grit, FEEDBACK * grit, FOLD * grit];
        let now = Now {
            rate: self.rate,
            seconds,
            beats,
            settles: approach(SETTLES_MS, self.rate / EVERY as f32),
            octaves,
            levels,
            lines: self.lines,
            gaps: self.gaps,
            unrest,
            filter: FILTER[0] + (FILTER[1] - FILTER[0]) * light,
            low_tone: LOW_TONE * db_to_gain(-LOW_TONE_FALLS_DB * light),
            air: NOISE * ((light - NOISE_FROM) / (1.0 - NOISE_FROM)).max(0.0).powi(2),
            width: params[WIDTH],
            fade_in: params[FADE_IN].max(0.01),
            fade_out: params[FADE_OUT].max(0.01),
        };
        for voice in self.voices.iter_mut().filter(|voice| voice.sounding) {
            voice.sounding = voice.tick(&now);
        }
    }

    /// Where the sound is on the map: at home, or where its path has taken it from there.
    fn traveller(&self, params: &[f32]) -> [f32; 2] {
        let [tension, light, far_tension, far_light, ..] = self.now;
        let (reach, path, at) = (params[REACH], params[PATH].round(), AIMS * self.round);
        // A place that wanders, no further than 1 from nothing.
        let around = |seeds: [u32; 2]| {
            let [x, y] = seeds.map(|seed| wander(seed, at));
            let far = x.hypot(y).max(1.0);
            [reach * x / far, reach * y / far]
        };
        let [x, y] = if path == CIRCLE {
            let angle = TAU * self.round.fract() as f32;
            [tension + reach * angle.cos(), light + reach * angle.sin()]
        } else if path == WANDER {
            let [x, y] = around([1, 2]);
            [tension + x, light + y]
        } else if path == BETWEEN {
            // A slow line that is pushed to one end or the other: it stays near home or near
            // far for a long time, and now and then crosses. A song starts at home.
            let slow = line(at, |turn| if turn <= 0 { -1.0 } else { chance(3, turn) });
            let across = 0.5 + 0.5 * (STEEP * slow).tanh();
            let [x, y] = around([4, 5]);
            [tension + (far_tension - tension) * across + x, light + (far_light - light) * across + y]
        } else {
            [tension, light]
        };
        [x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)]
    }

    fn event(&mut self, e: &Event, params: &[f32]) {
        match e.kind {
            SONG_AT if !self.played => {
                // The slow things are worked out anew from here, at once.
                self.waits = 0;
                let seconds = e.pitch * 60.0 / (e.velocity as f64).max(1.0);
                self.round = e.pitch / params[CYCLE].max(1.0) as f64;
                self.slid = direction(params) * e.pitch / params[SLIDE_TIME].max(1.0) as f64;
                let unrest = if self.placed { self.now[4] } else { params[UNREST].clamp(0.0, 1.0) };
                self.lines = motions(params[MOTION], unrest).map(|motion| seconds * motion as f64);
            }
            // The effect of a note comes just before the note.
            NOTE_EFFECT if char::from_u32(e.step as u32) == Some(SLIDE) => self.slides = true,
            NOTE_ON => {
                let last = self.notes;
                self.notes += 1;
                let (pitch, velocity) = ((e.pitch as f32).log2(), e.velocity.clamp(0.0, 1.0));
                // A slide goes on from the note that started last, if it still sounds.
                let slides = std::mem::take(&mut self.slides);
                let before = self.voices.iter().position(|v| v.sounding && !v.cut && v.started == last);
                if let Some(at) = before.filter(|_| slides) {
                    let voice = &mut self.voices[at];
                    (voice.note, voice.held, voice.started) = (e.note, true, self.notes);
                    (voice.to, voice.glides, voice.velocity) = (pitch, params[GLIDE], velocity);
                    return;
                }
                // A note at the pitch of one that fades out takes it over, and the voice fades
                // in again from where it is: a pattern that loops holds its note with no gap.
                let fades = self.voices.iter().position(|v| v.sounding && !v.held && !v.cut && v.to == pitch);
                // Or else a free voice, or the one whose note ended longest ago, or the one
                // that has sounded longest. A voice that still sounds goes on from where it
                // is, at the new pitch, so that nothing clicks.
                let voice = match fades {
                    Some(at) => &mut self.voices[at],
                    None => self.voices.iter_mut().min_by_key(|v| (v.sounding, v.held, v.started)).unwrap(),
                };
                if !voice.sounding {
                    *voice = Voice::starts(e.step);
                }
                (voice.note, voice.held, voice.started) = (e.note, true, self.notes);
                (voice.sounding, voice.cut) = (true, false);
                if fades.is_none() {
                    (voice.pitch, voice.to, voice.glides) = (pitch, pitch, 0.0);
                }
                (voice.velocity, voice.pan) = (velocity, 0.0);
            }
            NOTE_OFF => self.voices.iter_mut().filter(|v| v.note == e.note).for_each(|v| v.held = false),
            ALL_NOTES_OFF => self.voices.iter_mut().for_each(|v| v.held = false),
            NOTE_CUT => self.voices.iter_mut().filter(|v| v.note == e.note).for_each(|v| v.cut = true),
            NOTE_VOLUME => self
                .voices
                .iter_mut()
                .filter(|v| v.held && v.note == e.note)
                .for_each(|v| v.velocity = e.velocity.clamp(0.0, 1.0)),
            NOTE_PAN => self
                .voices
                .iter_mut()
                .filter(|v| v.held && v.note == e.note)
                .for_each(|v| v.pan = e.velocity.clamp(-1.0, 1.0)),
            _ => {}
        }
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32]) {
        for (left, right) in left.iter_mut().zip(right) {
            if self.waits == 0 {
                self.waits = EVERY;
                self.tick(params);
            }
            self.waits -= 1;
            let mut sum = [0.0; 2];
            for voice in self.voices.iter_mut().filter(|voice| voice.sounding) {
                let sound = voice.next(self.bends);
                sum = [sum[0] + sound[0], sum[1] + sound[1]];
            }
            (*left, *right) = (limited(sum[0]), limited(sum[1]));
        }
    }

    /// Writes what the parts show: where the sound is on the map, the tones of each note,
    /// and the rates that the beat and the motion are spread to.
    fn report(&self, meters: &mut [f32]) {
        let Some((place, rest)) = meters.split_first_chunk_mut::<{ map::READINGS }>() else { return };
        *place = self.place;
        let Some((shown, rest)) = rest.split_at_mut_checked(tones::READINGS) else { return };
        shown.fill(0.0);
        for (voice, shown) in self.voices.iter().zip(shown.as_chunks_mut::<{ tones::FOR_A_NOTE }>().0) {
            if !voice.sounding {
                continue;
            }
            let (levels, [cutoff, air]) = shown.split_last_chunk_mut::<2>().unwrap();
            for (tone, shown) in voice.tones.iter().chain([&voice.low]).zip(levels.as_chunks_mut::<2>().0) {
                *shown = [tone.hz, tone.level * voice.level];
            }
            (*cutoff, *air) = (voice.cutoff, voice.air * voice.level);
        }
        if let Some((spread, _)) = rest.split_first_chunk_mut::<{ rates::READINGS }>() {
            spread[..TONES].copy_from_slice(&self.gaps);
            spread[TONES..].copy_from_slice(&self.motions);
        }
    }
}

impl Module for Drone {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.drone", "Drone").outputs(&[Port::stereo("out")]).params(&[
        Param::new("tension", "", 0.0, 1.0, 0.15),
        Param::new("light", "", 0.0, 1.0, 0.3),
        Param::new("unrest", "", 0.0, 1.0, 0.4),
        Param::new("grit", "", 0.0, 1.0, 0.1),
        Param::new("far tension", "", 0.0, 1.0, 0.6),
        Param::new("far light", "", 0.0, 1.0, 0.5),
        Param::switch("path", &PATHS, 2),
        Param::new("reach", "", 0.0, 0.5, 0.15),
        Param::new("cycle", "beats", 4.0, 1024.0, 192.0).exponential(),
        Param::new("travel", "beats", 0.25, 256.0, 16.0).exponential(),
        Param::new("beat", "Hz", 0.001, 20.0, 0.3).exponential(),
        Param::new("motion", "Hz", 0.001, 2.0, 0.025).exponential(),
        Param::new("fade in", "beats", 0.25, 256.0, 8.0).exponential(),
        Param::new("fade out", "beats", 0.25, 256.0, 32.0).exponential(),
        Param::new("glide", "beats", 0.25, 256.0, 4.0).exponential(),
        Param::new("slide", "beats", 4.0, 256.0, 128.0).exponential(),
        Param::switch("slide direction", &DIRECTIONS, 0),
        Param::new("width", "", 0.0, 1.0, 0.7),
        Param::new("volume", "dB", -60.0, 6.0, -12.0),
    ]);
    const HELP: Help = Help::new(
        "A sound that is held for a long time and changes slowly, for dark and uneasy music. A note is eight tones. Each tone is two sines a little apart, so it swells and fades by itself. Under them is a low tone, and over them is noise at the pitches of the tones. Four settings steer all of it: tension, light, unrest and grit. Tension and light are a place on a map, and the sound moves about in the map by itself. Times are in beats, so they follow the tempo. Up to four notes sound at once. A song sounds the same each time it is played from the same place. While a pattern loops, the sound goes on changing.",
        &[
            Str::new(
                "Home on the map, across. It sets which tones a note is made of: from one note in octaves, through fifths, the overtones of the note, a minor chord, a chord with a tritone and a tight swarm, to the tones of a metal bar. With more tension, the eight tones swell at rates that are further apart.",
            ),
            Str::new(
                "Home on the map, up. At the bottom only the low tones are heard, and the filter is closed. Higher, the high tones come up and the filter opens. From 40 % a noise of air comes in at the pitches of the tones.",
            ),
            Str::new(
                "How much the tones move by themselves. At 0 nothing moves. Higher, the pitch of each tone drifts, up to half a semitone, its level swells, and it moves between left and right. The eight tones move at rates that are further apart.",
            ),
            Str::new(
                "How torn the sound is. At 0 the tones are pure. Higher, each tone bends the next tone and itself, and the wave is folded. That adds overtones that are not in tune.",
            ),
            Str::new("The second place on the map, across. Only the path \"between\" goes there."),
            Str::new("The second place on the map, up."),
            Str::new(
                "How the sound moves on the map by itself. Still: it stays at home. Circle: it goes round home. Wander: it moves round home with no pattern. Between: it stays near home or near the far place for a long time, and crosses at times that cannot be known.",
            ),
            Str::new("How far from home the sound goes by itself, as a share of the map."),
            Str::new(
                "How many beats one turn of the path takes. With \"wander\" and \"between\" the sound has two new aims in that time.",
            ),
            Str::new(
                "How many beats the sound takes to get there when tension, light, the far place, unrest or grit is changed while a note sounds. A step in a pattern is then a slow move.",
            ),
            Str::new(
                "How far apart the two sines of a tone are, in Hz. That is how many times a second the tone swells. Under 1 Hz it is a slow swell, some Hz is a tremor, and over 15 Hz it is rough.",
            ),
            Str::new("How fast the drift and the swell of unrest move, in Hz. 0.025 Hz is one new aim in 40 seconds."),
            Str::new("How many beats a note takes to come in."),
            Str::new("How many beats a note takes to fade out when it ends."),
            Str::new("How many beats the pitch takes to get to the new note in a slide (effect G)."),
            Str::new("With the slide direction down or up: how many beats the tones take to slide one octave."),
            Str::new(
                "Down or up, all the tones slide with no end. A tone that leaves at one end comes back at the other, and it is silent there, so the slide never arrives. The tones are spread over four octaves.",
            ),
            Str::new("How far the tones are spread between left and right."),
            Str::new("How loud the module is."),
        ],
    );

    const LISTING: Listing = Listing::new(group::SYNTH).effects(&[effect::shared(
        SLIDE,
        "The pitch moves to this note from the note before, over the beats of the glide setting",
    )]);

    const PARTS: &'static [Part] = &[
        Part::map(
            "the map",
            &[
                TENSION as u32,
                LIGHT as u32,
                FAR_TENSION as u32,
                FAR_LIGHT as u32,
                REACH as u32,
                PATH as u32,
                UNREST as u32,
            ],
        ),
        Part::group("the map", &[TENSION as u32, LIGHT as u32, UNREST as u32, GRIT as u32]),
        Part::group("path", &[PATH as u32, REACH as u32, FAR_TENSION as u32, FAR_LIGHT as u32]),
        Part::tones("the tones now"),
        Part::rates("how fast things move", &[BEAT as u32, MOTION as u32, CYCLE as u32]),
        Part::group("how fast things move", &[BEAT as u32, MOTION as u32, CYCLE as u32]),
        Part::group("times", &[TRAVEL as u32, FADE_IN as u32, FADE_OUT as u32, GLIDE as u32]),
        Part::group("slide direction", &[SLIDES as u32, SLIDE_TIME as u32]),
    ];

    const PRESETS: &'static [Preset] = &[
        Preset::new(
            "Black water",
            &[Set::new(TENSION, 0.05), Set::new(LIGHT, 0.2), Set::new(UNREST, 0.5), Set::new(BEAT, 0.2)],
        ),
        Preset::new(
            "Cathedral",
            &[
                Set::new(TENSION, 0.17),
                Set::new(LIGHT, 0.5),
                Set::new(UNREST, 0.25),
                Set::new(GRIT, 0.0),
                Set::new(PATH, map::CIRCLE),
                Set::new(REACH, 0.06),
                Set::new(BEAT, 0.12),
            ],
        ),
        Preset::new(
            "Swarm",
            &[
                Set::new(TENSION, 0.83),
                Set::new(LIGHT, 0.5),
                Set::new(UNREST, 0.7),
                Set::new(GRIT, 0.2),
                Set::new(REACH, 0.08),
                Set::new(BEAT, 2.5),
                Set::new(MOTION, 0.08),
            ],
        ),
        Preset::new(
            "Iron",
            &[
                Set::new(TENSION, 1.0),
                Set::new(LIGHT, 0.55),
                Set::new(UNREST, 0.35),
                Set::new(GRIT, 0.45),
                Set::new(REACH, 0.05),
                Set::new(BEAT, 0.7),
            ],
        ),
        Preset::new(
            "Wind",
            &[
                Set::new(TENSION, 0.33),
                Set::new(LIGHT, 0.95),
                Set::new(UNREST, 0.8),
                Set::new(GRIT, 0.0),
                Set::new(REACH, 0.05),
                Set::new(MOTION, 0.06),
            ],
        ),
        Preset::new(
            "Endless fall",
            &[
                Set::new(TENSION, 0.0),
                Set::new(LIGHT, 0.5),
                Set::new(UNREST, 0.2),
                Set::new(PATH, map::STILL),
                Set::new(SLIDES, DOWN),
                Set::new(SLIDE_TIME, 64.0),
            ],
        ),
        Preset::new(
            "Two rooms",
            &[
                Set::new(TENSION, 0.1),
                Set::new(LIGHT, 0.25),
                Set::new(FAR_TENSION, 0.75),
                Set::new(FAR_LIGHT, 0.6),
                Set::new(PATH, map::BETWEEN),
                Set::new(REACH, 0.05),
                Set::new(CYCLE, 256.0),
            ],
        ),
        Preset::new(
            "Torn",
            &[
                Set::new(TENSION, 0.67),
                Set::new(LIGHT, 0.4),
                Set::new(UNREST, 0.6),
                Set::new(GRIT, 0.9),
                Set::new(BEAT, 6.0),
            ],
        ),
    ];

    fn new() -> Self {
        Self {
            rate: 48_000.0,
            tempo: 120.0,
            voices: [Voice::default(); NOTES],
            notes: 0,
            slides: false,
            waits: 0,
            octaves: STACKS.map(|stack| stack.map(f32::log2)),
            placed: false,
            played: false,
            now: [0.0; 6],
            to: [0.0; 6],
            travels: 0.0,
            round: 0.0,
            slid: 0.0,
            lines: [0.0; TONES],
            place: [0.0; 2],
            bends: [0.0; 3],
            gaps: [0.0; TONES],
            motions: [0.0; TONES],
            gain: 0.0,
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    fn process(&mut self, p: &mut Process) {
        self.tempo = p.song.tempo.max(1.0);
        let frames = p.frames;
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        let mut from = 0;
        for e in p.events {
            let to = (e.offset as usize).clamp(from, frames);
            self.render(&mut left[from..to], &mut right[from..to], p.params);
            self.event(e, p.params);
            from = to;
        }
        self.render(&mut left[from..], &mut right[from..], p.params);
        self.played = p.song.playing != 0;

        let target = db_to_gain(p.params[VOLUME]);
        let glide = approach(20.0, self.rate);
        for (l, r) in left.iter_mut().zip(right) {
            self.gain += (target - self.gain) * glide;
            *l *= self.gain;
            *r *= self.gain;
        }
        self.report(p.meters);
    }
}
