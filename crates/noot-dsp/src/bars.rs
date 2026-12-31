//! A bar, a plate or a tube that is struck with a mallet, worked out from a model and not
//! from a recording: each of its overtones is a tone that rings and dies away by itself
//! (modal synthesis).

use std::f32::consts::{PI, TAU};

/// The most overtones a bar can have. A kettledrum has the most: eight and its sub-bass.
pub const OVERTONES: usize = 9;
/// A bar is quiet when every overtone is below this.
const QUIET: f32 = 1e-5;
/// The pitch at which an overtone rings for as long as its table says.
pub const MIDDLE_C: f32 = 261.63;

/// One overtone of an instrument: how many times the pitch of the note it is, how loud it
/// is, and how many seconds it takes to die away (to fall by 60 dB) at middle C.
#[derive(Clone, Copy)]
pub struct Overtone {
    pub ratio: f32,
    pub level: f32,
    pub ring: f32,
}

impl Overtone {
    pub const fn new(ratio: f32, level: f32, ring: f32) -> Self {
        Self { ratio, level, ring }
    }
}

/// How a bar is struck. Each setting goes from 0 to 1 but `ring`.
#[derive(Clone, Copy)]
pub struct Strike {
    /// How hard the mallet is. A soft one is on the bar for longer, and that takes the highs away.
    pub mallet: f32,
    /// Where the bar is struck: from 0, its middle, to 1, its end.
    pub at: f32,
    /// How much is heard of the tube under the bar, which sounds the note itself.
    pub tube: f32,
    /// How many times as long as usual the bar rings.
    pub ring: f32,
    /// How much shorter a note rings for each octave it is above middle C: 0 is not at all,
    /// and 1 is half as long.
    pub falls: f32,
}

/// A tone that turns and dies away by itself.
#[derive(Clone, Copy, Default)]
struct Tone {
    /// One frame turns it by an angle and makes it a little smaller.
    turn: [f32; 2],
    at: [f32; 2],
    level: f32,
}

#[derive(Clone, Copy, Default)]
pub struct Bar {
    tones: [Tone; OVERTONES],
    /// The mallet is on the bar for this many frames, and has been for `at` of them.
    touch: usize,
    at: usize,
    click: f32,
}

impl Bar {
    /// Strikes the bar, which then sounds at `hz`. What it was doing is forgotten.
    pub fn strike(&mut self, hz: f32, level: f32, overtones: &[Overtone], strike: &Strike, rate: f32) {
        self.tones = [Tone::default(); OVERTONES];
        self.strike_on(hz, level, overtones, strike, rate);
    }

    /// Strikes a bar that may still be moving from the stroke before, which it goes on
    /// doing: a roll on a bar.
    pub fn strike_on(&mut self, hz: f32, level: f32, overtones: &[Overtone], strike: &Strike, rate: f32) {
        let at = strike.at.clamp(0.0, 1.0);
        let moving: [Overtone; OVERTONES] = std::array::from_fn(|number| match overtones.get(number) {
            Some(overtone) => Overtone { level: overtone.level * moves(number + 1, at), ..*overtone },
            None => Overtone::new(1.0, 0.0, 1.0),
        });
        self.strike_again(hz, level, &moving[..overtones.len().min(OVERTONES)], strike, rate);
    }

    /// Strikes something that may still be moving from the stroke before, which it goes on
    /// doing: the skin of a drum in a roll. The overtones are taken as they are given:
    /// `strike.at` is not looked at.
    pub fn strike_again(&mut self, hz: f32, level: f32, overtones: &[Overtone], strike: &Strike, rate: f32) {
        let turn = rate / hz;
        // A hard mallet is on the bar for a fiftieth of a turn of the note, a soft one for half.
        let mallet = strike.mallet.clamp(0.0, 1.0);
        self.touch = ((turn * 0.5 * 0.04f32.powf(mallet)) as usize).max(2);
        self.at = 0;
        self.click = 0.3 * mallet * level;
        let longer = strike.ring * (MIDDLE_C / hz).powf(strike.falls);
        for (number, (tone, overtone)) in self.tones.iter_mut().zip(overtones).enumerate() {
            let w = TAU * hz * overtone.ratio / rate;
            if w >= 0.9 * PI {
                tone.level = 0.0;
                continue;
            }
            // The tube sounds the note itself: that is louder for it, and it dies away sooner.
            let (louder, sooner) =
                if number == 0 { (1.0 + 2.0 * strike.tube, 1.0 - 0.4 * strike.tube) } else { (1.0, 1.0) };
            let smaller = (-6.908 / ((overtone.ring * longer * sooner).max(0.001) * rate)).exp();
            tone.turn = [smaller * w.cos(), smaller * w.sin()];
            tone.level = level * overtone.level * louder;
        }
    }

    /// The next frame. `motor` is how loud the note itself is for now, from 0 to 1: the
    /// discs of a vibraphone open and close its tubes. `damp` is under 1 while a hand or a
    /// pedal stops the bar, and 1 while it is free.
    pub fn next(&mut self, motor: f32, damp: f32) -> f32 {
        let hit = if self.at < self.touch {
            self.at += 1;
            (1.0 - (TAU * (self.at as f32 - 0.5) / self.touch as f32).cos()) / self.touch as f32
        } else {
            0.0
        };
        let mut sound = self.click * hit;
        for (number, tone) in self.tones.iter_mut().enumerate() {
            let [re, im] = tone.at;
            tone.at = [
                (tone.turn[0] * re - tone.turn[1] * im + tone.level * hit) * damp,
                (tone.turn[1] * re + tone.turn[0] * im) * damp,
            ];
            sound += tone.at[1] * if number == 0 { motor } else { 1.0 };
        }
        sound
    }

    /// The bar has all but stopped moving.
    pub fn quiet(&self) -> bool {
        self.at >= self.touch && self.tones.iter().all(|tone| tone.at[0].abs() + tone.at[1].abs() < QUIET)
    }
}

/// How much overtone `number` (from 1, the note itself) moves at a place on the bar: 0 is
/// its middle and 1 its end. An even overtone does not move in the middle, so a bar struck
/// there has none of it.
fn moves(number: usize, at: f32) -> f32 {
    let angle = (number as f32 + 0.5) * PI * at / 2.0;
    if number % 2 == 1 { angle.cos().abs() } else { angle.sin().abs() }
}
