//! MIDI clock: the pulses that keep two machines in time, as they are sent and as they are
//! followed.

use noot_core::{TICKS_PER_BEAT, Tick};
use std::ops::Range;

/// From one pulse to the next: there are 24 to a beat.
const PULSE: Tick = TICKS_PER_BEAT / 24;
/// A place in the song is sent in sixteenths.
const SIXTEENTH: Tick = TICKS_PER_BEAT / 4;

/// How many pulses the time of a pulse is evened out over: a beat.
const OVER: u32 = 24;
/// This many pulses in a row that are nowhere near where they should be are a new tempo.
const ASTRAY: usize = 6;
/// With no pulse for this long the cable is out, in nanoseconds.
const LOST: f64 = 250e6;
/// How much of the way back to its place the song makes in a second, as long as the tempo is
/// not more than `MOST` out for it.
const PULL: f64 = 2.0;
const MOST: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    Pulse,
    Start,
    Continue,
    Stop,
    /// Where to continue from, in sixteenths from the start of the song.
    Position(u16),
}

/// A message of an outside clock, and when it arrived, in nanoseconds on the clock that the
/// blocks of sound are timed by.
#[derive(Clone, Copy, Debug)]
pub struct LiveClock {
    pub at: u64,
    pub clock: Clock,
}

impl Clock {
    fn bytes(self) -> [u8; 3] {
        match self {
            Clock::Position(at) => [0xF2, at as u8 & 0x7F, (at >> 7) as u8 & 0x7F],
            Clock::Pulse => [0xF8, 0, 0],
            Clock::Start => [0xFA, 0, 0],
            Clock::Continue => [0xFB, 0, 0],
            Clock::Stop => [0xFC, 0, 0],
        }
    }
}

/// The clock that is sent.
#[derive(Default)]
pub(crate) struct Sender {
    pub on: bool,
    /// The other machine has been told that the song plays.
    going: bool,
}

impl Sender {
    /// Gives `send` the messages of a chunk, each with the tick it goes out on. A song that has
    /// `jumped` stops the other machine, and has it go on from the new place at the next
    /// sixteenth.
    pub fn play(&mut self, ticks: Range<Tick>, jumped: bool, mut send: impl FnMut(Tick, [u8; 3])) {
        if jumped || !self.on {
            self.stop(|bytes| send(ticks.start, bytes));
        }
        let first = -(-ticks.start).div_euclid(PULSE) * PULSE;
        for at in (first..ticks.end).step_by(PULSE as usize).filter(|at| self.on && *at >= 0) {
            if !self.going {
                match u16::try_from(at / SIXTEENTH) {
                    _ if at % SIXTEENTH != 0 => continue,
                    Ok(0) => send(at, Clock::Start.bytes()),
                    Ok(sixteenth @ ..0x4000) => {
                        send(at, Clock::Position(sixteenth).bytes());
                        send(at, Clock::Continue.bytes());
                    }
                    // Further than a place can be sent.
                    _ => send(at, Clock::Continue.bytes()),
                }
                self.going = true;
            }
            send(at, Clock::Pulse.bytes());
        }
    }

    pub fn stop(&mut self, send: impl FnOnce([u8; 3])) {
        if std::mem::take(&mut self.going) {
            send(Clock::Stop.bytes());
        }
    }
}

/// What an outside clock has the song do.
pub(crate) enum Order {
    Play(Tick),
    Stop,
}

/// How fast to play the next block.
#[derive(Clone, Copy)]
pub(crate) struct Pace {
    /// The tempo of the outside clock.
    pub tempo: f64,
    /// The tempo to play at to stay with it, or to get back to it.
    pub speed: f64,
}

/// The outside clock that is followed. Its pulses come a little early or late, so a line is
/// laid through the last of them: where the line says a pulse is counts, and not when it came.
/// All times are in nanoseconds.
#[derive(Default)]
pub(crate) struct Follower {
    /// When the last pulse was, and the time from each to the next, by the line.
    at: f64,
    gap: f64,
    /// How many pulses the line goes through.
    seen: u32,
    /// When the last pulses came, the newest last.
    came: [f64; ASTRAY],
    /// How many of them, up to the newest, were nowhere near the line.
    astray: usize,
    /// Where in the song the last pulse was. None where the song was not started by the
    /// clock: it is then on the pulse nearest to it.
    place: Option<Tick>,
    /// Where the song starts with the next pulse.
    starts: Option<Tick>,
    /// Where the song goes on from after a stop.
    resumes: Tick,
    /// How far the song is behind, evened out.
    behind: f64,
}

impl Follower {
    pub fn hear(&mut self, heard: LiveClock) -> Option<Order> {
        match heard.clock {
            Clock::Pulse => {
                self.pulse(heard.at as f64);
                if let Some(place) = &mut self.place {
                    *place += PULSE;
                }
                let from = self.starts.take()?;
                (self.place, self.behind) = (Some(from), 0.0);
                return Some(Order::Play(from));
            }
            Clock::Start => self.starts = Some(0),
            Clock::Continue => self.starts = Some(self.resumes),
            Clock::Position(sixteenth) => self.resumes = sixteenth as Tick * SIXTEENTH,
            Clock::Stop => {
                self.resumes = self.place.take().map_or(0, |place| place + PULSE);
                self.starts = None;
                return Some(Order::Stop);
            }
        }
        None
    }

    fn pulse(&mut self, at: f64) {
        if at - self.came[ASTRAY - 1] > LOST {
            (self.seen, self.astray, self.place) = (0, 0, None);
        }
        self.came.rotate_left(1);
        self.came[ASTRAY - 1] = at;
        // A line through a few pulses that are not even says little of where the next one is.
        let near = (self.gap / 4.0).max(4e6) * (1.0 + 4.0 / self.seen as f64);
        let astray = self.seen > 1 && (at - self.at - self.gap).abs() > near;
        self.astray = if astray { self.astray + 1 } else { 0 };
        if self.astray == ASTRAY {
            (self.seen, self.astray) = (0, 0);
            self.came.into_iter().for_each(|at| self.lay(at));
        } else if astray {
            // The other machine was busy, and its pulses will be on the line again.
            self.at += self.gap;
        } else {
            self.lay(at);
        }
    }

    /// Lays the line through one more pulse: the straight line that is nearest to all of them
    /// so far, and once there are `OVER` of them, one that forgets the oldest.
    fn lay(&mut self, at: f64) {
        self.seen = (self.seen + 1).min(OVER);
        if self.seen == 1 {
            self.at = at;
            return;
        }
        let (n, late) = (self.seen as f64, at - self.at - self.gap);
        self.at += self.gap + late * 2.0 * (2.0 * n - 1.0) / (n * (n + 1.0));
        self.gap += late * 6.0 / (n * (n + 1.0));
    }

    /// The song is somewhere else now, and the clock has nothing to do with it.
    pub fn moved(&mut self, by: Option<Tick>) {
        self.place = by.and_then(|by| Some(self.place? + by));
        self.behind = 0.0;
    }

    /// The tempo of the clock, once it is known.
    pub fn tempo(&self) -> Option<f64> {
        (self.gap > 0.0).then(|| 60e9 / 24.0 / self.gap)
    }

    /// How fast to play a block that is heard at `heard` and is `length` long, where the song
    /// is `here`, in ticks. An error is the place the song should be at: it is too far off to
    /// be led there.
    pub fn steer(&mut self, heard: u64, length: f64, here: f64) -> Option<Result<Pace, Tick>> {
        let tempo = self.tempo()?;
        let since = (heard as f64 - self.at) / self.gap;
        let here = here / PULSE as f64;
        let place = *self.place.get_or_insert((here - since).round() as Tick * PULSE);
        let pulses = (place / PULSE) as f64 + since;
        // A quarter of a beat.
        if (pulses - here).abs() > 6.0 {
            self.behind = 0.0;
            return Some(Err((pulses * PULSE as f64).round() as Tick));
        }
        // When a block is asked for is not even either.
        self.behind += ((pulses - here) * self.gap - self.behind) * (length / 100e6).min(1.0);
        Some(Ok(Pace { tempo, speed: tempo * (1.0 + (self.behind * 1e-9 * PULL).clamp(-MOST, MOST)) }))
    }
}
