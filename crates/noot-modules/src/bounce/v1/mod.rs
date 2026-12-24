//! Bouncing ball: a note effect that plays a note again and again as a ball bounces, each
//! gap shorter than the one before. The research and the reasons are in
//! `design/BOUNCING_BALL.md`.

use noot_module_api::*;

/// The most balls that can bounce at once. One more is not dropped.
const BALLS: usize = 8;

pub const FIRST_GAP: usize = 0;
pub const BOUNCE: usize = 1;
pub const SHORTEST_GAP: usize = 2;
pub const LOOP: usize = 3;
pub const FADE: usize = 4;
pub const LENGTH: usize = 5;

const OFF_ON: [Str; 2] = [Str::new("off"), Str::new("on")];

/// The ball of one key.
#[derive(Clone, Copy, Default)]
struct Ball {
    /// It bounces, or it rests with its key still down. A ball that does neither is free.
    dropped: bool,
    /// The key that dropped it.
    note: u32,
    step: i32,
    pitch: f64,
    velocity: f32,
    /// How many times its gap has got shorter: the gap is the first gap, times the bounce
    /// as often as this.
    bounces: i32,
    /// It is on its way back in a loop: its gaps get longer.
    back: bool,
    /// How many frames it is until its next hit. None once it rests.
    until: Option<f64>,
    /// The note that was sent and not yet let go, and how many frames it has left.
    sounding: Option<(u32, f64)>,
}

impl Ball {
    /// How many frames it is until something happens to it: the end of the note that
    /// sounds, or its next hit.
    fn next(&self) -> Option<f64> {
        let ends = self.sounding.map(|(_, left)| left);
        match (ends, self.until) {
            (Some(ends), Some(hits)) => Some(ends.min(hits)),
            (ends, hits) => ends.or(hits),
        }
    }

    /// Lets so many frames go by.
    fn pass(&mut self, frames: f64) {
        if let Some(until) = &mut self.until {
            *until -= frames;
        }
        if let Some((_, left)) = &mut self.sounding {
            *left -= frames;
        }
    }
}

/// Plays each note it is played again and again, as a ball bounces, along its note links.
/// It makes no sound.
pub struct Bounce {
    rate: f64,
    balls: [Ball; BALLS],
    /// How many frames the first gap was when it was last looked at.
    first: f64,
    /// Counts the notes that are sent, so that each has a number of its own.
    sent: u32,
}

impl Module for Bounce {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.bounce", "Bouncing ball").params(&[
        Param::new("first gap", "ms", 20.0, 4000.0, 500.0).exponential(),
        Param::new("bounce", "", 0.3, 0.98, 0.75),
        Param::new("shortest gap", "ms", 5.0, 500.0, 30.0).exponential(),
        Param::switch("loop", &OFF_ON, 0),
        Param::new("fade", "", 0.0, 1.0, 0.5),
        Param::new("length", "", 0.05, 1.0, 0.5),
    ]);
    const HELP: Help = Help::new(
        "Plays a note again and again as a ball bounces: each gap is shorter than the one before, until the ball rests. It makes no sound: draw a note link from it to the module it is to play, or to several. Play it from its own pattern or from the keys. Each key drops a ball of its own, and a key that is let go, or an OFF in a pattern, stops its ball.",
        &[
            Str::new(
                "How long it is from the first hit to the second. A new one holds this in beats, so the fall keeps time with the song: with the bounce at 0.75, the whole fall is four times this long.",
            ),
            Str::new(
                "How much of each gap the next gap is. Near 1 is a ball that bounces well, with many hits. Lower is a dead ball, with few.",
            ),
            Str::new("The limit: a gap that would be shorter than this is not played."),
            Str::new(
                "Off: at the limit the ball rests, and no more notes come. On: at the limit the ball goes back, with each gap longer than the one before, to the first gap. Then it comes down again, and so on until the key is let go.",
            ),
            Str::new(
                "How much quieter the hits get as the gaps get shorter. 0 is not at all. At 1 a hit is as much quieter as its gap is shorter than the first.",
            ),
            Str::new("How long each note lasts, as a part of its gap: 1 is all of it."),
        ],
    );

    const LISTING: Listing = Listing::new(group::NOTES);

    fn new() -> Self {
        Self { rate: 48_000.0, balls: [Ball::default(); BALLS], first: 0.0, sent: 0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate;
    }

    fn process(&mut self, p: &mut Process) {
        let mut from = 0;
        for e in p.events {
            let to = (e.offset as usize).min(p.frames);
            self.run(from, to, p.params, &mut p.sent);
            self.event(e, to as u32, &mut p.sent);
            from = to;
        }
        self.run(from, p.frames, p.params, &mut p.sent);
    }
}

impl Bounce {
    fn event(&mut self, e: &Event, offset: u32, sent: &mut Sent) {
        let stop = |ball: &mut Ball, sent: &mut Sent| {
            if let Some((note, _)) = ball.sounding {
                sent.send(Event { offset, kind: NOTE_OFF, note, step: 0, pitch: 0.0, velocity: 0.0 });
            }
            *ball = Ball::default();
        };
        match e.kind {
            NOTE_ON => {
                // A key that goes down again drops its ball again.
                let its = self.balls.iter().position(|ball| ball.dropped && ball.note == e.note);
                let Some(at) = its.or(self.balls.iter().position(|ball| !ball.dropped)) else { return };
                stop(&mut self.balls[at], sent);
                // The first hit is at this frame.
                self.balls[at] = Ball {
                    dropped: true,
                    note: e.note,
                    step: e.step,
                    pitch: e.pitch,
                    velocity: e.velocity,
                    until: Some(0.0),
                    ..Ball::default()
                };
            }
            NOTE_OFF | NOTE_CUT => self
                .balls
                .iter_mut()
                .filter(|ball| ball.dropped && ball.note == e.note)
                .for_each(|ball| stop(ball, sent)),
            ALL_NOTES_OFF => self.balls.iter_mut().filter(|ball| ball.dropped).for_each(|ball| stop(ball, sent)),
            _ => {}
        }
    }

    /// Goes through the frames from `from` up to `to`, and sends the notes that fall in them.
    fn run(&mut self, from: usize, to: usize, params: &[f32], sent: &mut Sent) {
        let ms = 0.001 * self.rate;
        let first = (params[FIRST_GAP] as f64 * ms).max(1.0);
        // The first gap is another length now, as after a change of tempo: as much is left
        // of each gap as was left of it before. The fall then stays on the beat.
        if self.first > 0.0 && first != self.first {
            let longer = first / self.first;
            for ball in &mut self.balls {
                ball.until = ball.until.map(|until| until * longer);
                ball.sounding = ball.sounding.map(|(note, left)| (note, left * longer));
            }
        }
        self.first = first;
        let (bounce, shortest) = (params[BOUNCE].clamp(0.3, 0.98) as f64, params[SHORTEST_GAP] as f64 * ms);
        let (looped, fade) = (params[LOOP] >= 0.5, params[FADE] as f64);
        let length = params[LENGTH].clamp(0.05, 1.0) as f64;
        let mut at = from as f64;
        // What comes first, of all the balls.
        while let Some(next) = self.balls.iter().filter_map(Ball::next).min_by(f64::total_cmp) {
            let next = next.max(0.0);
            if at + next >= to as f64 {
                break;
            }
            at += next;
            let offset = at as u32;
            let note_off = |note: u32| Event { offset, kind: NOTE_OFF, note, step: 0, pitch: 0.0, velocity: 0.0 };
            for ball in &mut self.balls {
                ball.pass(next);
                if let Some((note, _)) = ball.sounding.filter(|(_, left)| *left <= 0.0) {
                    sent.send(note_off(note));
                    ball.sounding = None;
                }
                if !ball.until.is_some_and(|until| until <= 0.0) {
                    continue;
                }
                if let Some((note, _)) = ball.sounding.take() {
                    sent.send(note_off(note));
                }
                // A ball that hits the floor harder is louder, and stays in the air longer.
                let shorter = bounce.powi(ball.bounces);
                let gap = first * shorter;
                self.sent = self.sent.wrapping_add(1) & 0xFFFF;
                sent.send(Event {
                    offset,
                    kind: NOTE_ON,
                    note: self.sent,
                    step: ball.step,
                    pitch: ball.pitch,
                    velocity: ball.velocity * shorter.powf(fade) as f32,
                });
                ball.sounding = Some((self.sent, length * gap));
                ball.until = Some(gap);
                // The gap after this one: shorter, or longer on the way back. At the limit
                // the ball turns back or rests, and at the first gap it comes down again.
                let can_be_shorter = gap * bounce >= shortest;
                if ball.back && ball.bounces > 0 {
                    ball.bounces -= 1;
                } else if can_be_shorter {
                    (ball.back, ball.bounces) = (false, ball.bounces + 1);
                } else if !looped {
                    ball.until = None;
                } else if ball.bounces > 0 {
                    (ball.back, ball.bounces) = (true, ball.bounces - 1);
                }
            }
        }
        let left = to as f64 - at;
        self.balls.iter_mut().for_each(|ball| ball.pass(left));
    }
}
