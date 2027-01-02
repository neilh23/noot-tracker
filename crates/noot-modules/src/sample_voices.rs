//! Voices that play a recorded sound at the speed of a note. The sample player and the
//! first piano share them.

use noot_dsp::{CUT_MS, PAN_MS};
use noot_dsp::{Envelope, Place, Shape, approach, between};
use noot_module_api::*;

const VOICES: usize = 16;

/// A recorded sound as a voice plays it: its two sides, and the part that goes round when it
/// is looped, from this frame up to, not including, that one.
pub(crate) struct Sound<'a> {
    pub left: &'a [f32],
    pub right: &'a [f32],
    pub round: (usize, usize),
    /// At the end of that part the sound turns round and plays backwards to its start.
    pub back_and_forth: bool,
}

#[derive(Clone, Copy, Default)]
struct Voice {
    note: u32,
    held: bool,
    started: u32,
    slot: usize,
    /// Where it has got to in the sound, in frames of the sound.
    at: f64,
    /// Frames of the sound for each frame played.
    speed: f64,
    velocity: f32,
    place: Place,
    envelope: Envelope,
    fade: f32,
    cut: bool,
    /// It plays its sound to the end whatever the key does.
    one_shot: bool,
}

#[derive(Default)]
pub(crate) struct Voices {
    voices: [Voice; VOICES],
    notes: u32,
}

impl Voices {
    /// Starts the note of `e` on the voice that is free, or that has played the longest. It
    /// plays the sound of `slot`, and `speed` frames of it for each frame that is played.
    pub fn start(&mut self, e: &Event, slot: usize, speed: f64, one_shot: bool) {
        self.notes += 1;
        let voice = self.voices.iter_mut().min_by_key(|v| if v.envelope.idle() { 0 } else { v.started }).unwrap();
        *voice = Voice {
            note: e.note,
            held: true,
            started: self.notes,
            slot,
            at: 0.0,
            speed,
            velocity: e.velocity,
            place: Place::default(),
            envelope: voice.envelope,
            fade: 1.0,
            cut: false,
            one_shot,
        };
        voice.envelope.on();
    }

    /// What an event that is not the start of a note does. `to_its_end`: a voice that plays
    /// its sound to the end goes on when its key goes up.
    pub fn event(&mut self, e: &Event, to_its_end: bool) {
        match e.kind {
            NOTE_OFF | ALL_NOTES_OFF => {
                let all = e.kind == ALL_NOTES_OFF;
                let plays_on = |v: &Voice| v.one_shot && to_its_end;
                for voice in self.voices.iter_mut().filter(|v| v.held && (all || v.note == e.note && !plays_on(v))) {
                    voice.held = false;
                    voice.envelope.off();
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

    /// Adds what the voices play to the two sides. `sound` gives the sound of a slot, or
    /// `None` for a slot that is empty.
    pub fn render<'a>(
        &mut self,
        (left, right): (&mut [f32], &mut [f32]),
        shape: &Shape,
        gain: f32,
        looped: bool,
        rate: f32,
        sound: impl Fn(usize) -> Option<Sound<'a>>,
    ) {
        let cut = 1.0 / (CUT_MS * 0.001 * rate);
        let pan = approach(PAN_MS, rate);
        for voice in self.voices.iter_mut().filter(|v| !v.envelope.idle()) {
            // The slot may have been emptied or given a shorter sound since the note began.
            let Some(Sound { left: l, right: r, round, back_and_forth }) = sound(voice.slot) else {
                voice.envelope = Envelope::default();
                continue;
            };
            let last = l.len() as f64;
            let (from, to) = (round.0 as f64, round.1 as f64);
            // A loop that goes back and forth is played as a loop of twice the length: after
            // the end of the part come its frames again, the last one first.
            let back = if looped && back_and_forth { to - from } else { 0.0 };
            for i in 0..left.len() {
                if looped && voice.at >= to + back {
                    voice.at = from + (voice.at - to - back) % (to - from + back);
                } else if !looped && voice.at >= last {
                    voice.envelope = Envelope::default();
                    break;
                }
                if voice.cut {
                    voice.fade -= cut;
                }
                if voice.fade <= 0.0 {
                    voice.envelope = Envelope::default();
                    break;
                }
                let (whole, part) = (voice.at as usize, voice.at.fract() as f32);
                // The four frames around the place, held at the ends, or going round a loop.
                let frames = l.len() as i64;
                let (from, to, back) = (from as i64, to as i64, back as i64);
                let around = [-1, 0, 1, 2].map(|d| {
                    let j = whole as i64 + d;
                    match looped {
                        // On the way back, the frames of the loop from its last to its first.
                        true if j >= to && j < to + back => (2 * to - 1 - j) as usize,
                        // After the end of the loop comes its start again, and before a loop
                        // that is the whole sound comes its end.
                        true if j >= to => (from + j - to - back).min(frames - 1) as usize,
                        true if j < 0 && from == 0 && back == 0 => (to + j) as usize,
                        _ => j.clamp(0, frames - 1) as usize,
                    }
                });
                let level = voice.envelope.next(shape) * voice.velocity * voice.fade * gain;
                let sides = voice.place.next(pan);
                left[i] += between(around.map(|j| l[j]), part) * level * sides[0];
                right[i] += between(around.map(|j| r[j]), part) * level * sides[1];
                voice.at += voice.speed;
            }
        }
    }
}
