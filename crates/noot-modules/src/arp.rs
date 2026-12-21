use noot_module_api::*;

/// The most keys that can be held at once. One more is not taken.
const KEYS: usize = 16;
/// Where the random order starts. It starts here each time the first key goes down, so the
/// same keys give the same run in every pass of a render.
const SEED: u32 = 0x2545_F491;

pub const ORDER: usize = 0;
pub const STEP: usize = 1;
pub const OCTAVES: usize = 2;
pub const LENGTH: usize = 3;
pub const HOLD: usize = 4;

pub const UP: f32 = 0.0;
pub const DOWN: f32 = 1.0;
pub const UP_AND_DOWN: f32 = 2.0;
pub const AS_PLAYED: f32 = 3.0;
pub const RANDOM: f32 = 4.0;
const ORDERS: [Str; 5] =
    [Str::new("up"), Str::new("down"), Str::new("up and down"), Str::new("as played"), Str::new("random")];
const OFF_ON: [Str; 2] = [Str::new("off"), Str::new("on")];

/// A key that is held, or that is kept by the hold switch.
#[derive(Clone, Copy, Default)]
struct Key {
    note: u32,
    step: i32,
    pitch: f64,
    velocity: f32,
    /// The key is down. With hold on, a key that went up is kept.
    down: bool,
}

/// Turns the notes that are held into a run of single notes, which it sends along its
/// note links. It makes no sound.
pub struct Arp {
    rate: f64,
    /// The keys, in the order they went down.
    keys: [Key; KEYS],
    count: usize,
    /// How many notes of the run have been played.
    played: usize,
    running: bool,
    /// How many frames it is until the next note of the run.
    until: f64,
    /// How many frames a step was when it was last looked at.
    step: f64,
    /// The note that was sent and not yet let go, and how many frames it has left.
    sounding: Option<(u32, f64)>,
    /// Counts the notes that are sent, so that each has a number of its own.
    sent: u32,
    luck: u32,
}

impl Module for Arp {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.arp", "Arpeggiator").params(&[
        Param::switch("order", &ORDERS, 0),
        Param::new("step", "ms", 20.0, 2000.0, 125.0).exponential(),
        Param::new("octaves", "", 1.0, 4.0, 1.0),
        Param::new("length", "", 0.05, 1.0, 0.5),
        Param::switch("hold", &OFF_ON, 0),
    ]);
    const HELP: Help = Help::new(
        "Turns the notes that are held into a run of single notes, one after another. It makes no sound: draw a note link from it to the module it is to play, or to several. Play it from its own pattern or from the keys.",
        &[
            Str::new(
                "The order of the run: from the lowest note up, from the highest down, up and then down, in the order the keys went down, or at random.",
            ),
            Str::new(
                "How long it is from one note of the run to the next. A new arpeggiator holds this in beats, so the run keeps time with the song: a quarter of a beat is a sixteenth note.",
            ),
            Str::new(
                "How many octaves the run goes over: after the notes that are held come the same notes an octave up.",
            ),
            Str::new(
                "How long each note lasts, as a part of the step: 1 is all of it, so that one note runs into the next.",
            ),
            Str::new(
                "With hold on, the run goes on after the keys are let go, until other keys go down or the song stops.",
            ),
        ],
    );

    const LISTING: Listing = Listing::new(group::NOTES);

    fn new() -> Self {
        Self {
            rate: 48_000.0,
            keys: [Key::default(); KEYS],
            count: 0,
            played: 0,
            running: false,
            until: 0.0,
            step: 0.0,
            sounding: None,
            sent: 0,
            luck: SEED,
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate;
    }

    fn process(&mut self, p: &mut Process) {
        let mut from = 0;
        for e in p.events {
            let to = (e.offset as usize).min(p.frames);
            self.run(from, to, p.params, &mut p.sent);
            self.event(e, to as u32, p.params[HOLD] >= 0.5, &mut p.sent);
            from = to;
        }
        self.run(from, p.frames, p.params, &mut p.sent);
    }
}

impl Arp {
    fn event(&mut self, e: &Event, offset: u32, hold: bool, sent: &mut Sent) {
        match e.kind {
            NOTE_ON => {
                // With hold on, new keys after every key went up take the place of the old.
                if !self.keys[..self.count].iter().any(|key| key.down) {
                    self.count = 0;
                }
                if self.count < KEYS {
                    self.keys[self.count] =
                        Key { note: e.note, step: e.step, pitch: e.pitch, velocity: e.velocity, down: true };
                    self.count += 1;
                }
                if !self.running {
                    // The run starts at this frame, once every key that goes down at it is in.
                    (self.running, self.until, self.played, self.luck) = (true, 0.0, 0, SEED);
                }
            }
            NOTE_OFF | NOTE_CUT => {
                self.keys[..self.count].iter_mut().filter(|key| key.note == e.note).for_each(|key| key.down = false);
                if !hold {
                    self.keep_what_is_down();
                }
            }
            ALL_NOTES_OFF => self.count = 0,
            _ => {}
        }
        if self.count == 0 {
            self.stop(offset, sent);
        }
    }

    /// Forgets the keys that have gone up.
    fn keep_what_is_down(&mut self) {
        let mut kept = 0;
        for at in 0..self.count {
            if self.keys[at].down {
                self.keys[kept] = self.keys[at];
                kept += 1;
            }
        }
        self.count = kept;
    }

    fn stop(&mut self, offset: u32, sent: &mut Sent) {
        self.running = false;
        if let Some((note, _)) = self.sounding.take() {
            sent.send(Event { offset, kind: NOTE_OFF, note, step: 0, pitch: 0.0, velocity: 0.0 });
        }
    }

    /// Goes through the frames from `from` up to `to`, and sends the notes that fall in them.
    fn run(&mut self, from: usize, to: usize, params: &[f32], sent: &mut Sent) {
        if params[HOLD] < 0.5 && self.keys[..self.count].iter().any(|key| !key.down) {
            // Hold was switched off: the keys it kept are let go.
            self.keep_what_is_down();
            if self.count == 0 {
                self.stop(from as u32, sent);
            }
        }
        let step = (params[STEP] as f64 * 0.001 * self.rate).max(1.0);
        // A step is another length now, as after a change of tempo: as much is left of this
        // step as was left of it before. The run then stays on the beat.
        if self.step > 0.0 && step != self.step {
            let longer = step / self.step;
            self.until *= longer;
            if let Some((_, left)) = self.sounding.as_mut().filter(|(_, left)| *left != f64::MAX) {
                *left *= longer;
            }
        }
        self.step = step;
        let mut at = from as f64;
        loop {
            // What comes first: the end of the note that sounds, or the next note of the run.
            let ends = self.sounding.map(|(_, left)| left);
            let next = self.running.then_some(self.until);
            let first = match (ends, next) {
                (Some(ends), Some(next)) => ends.min(next),
                (ends, next) => match ends.or(next) {
                    Some(first) => first,
                    None => return,
                },
            };
            let first = first.max(0.0);
            if at + first >= to as f64 {
                break;
            }
            self.pass(first);
            at += first;
            let offset = at as u32;
            if let Some((note, _)) = self.sounding.filter(|(_, left)| *left <= 0.0) {
                sent.send(Event { offset, kind: NOTE_OFF, note, step: 0, pitch: 0.0, velocity: 0.0 });
                self.sounding = None;
            }
            if self.running && self.until <= 0.0 {
                if let Some((note, _)) = self.sounding.take() {
                    sent.send(Event { offset, kind: NOTE_OFF, note, step: 0, pitch: 0.0, velocity: 0.0 });
                }
                let (key, octave) = self.pick(params[ORDER].round(), params[OCTAVES].round().clamp(1.0, 4.0) as usize);
                self.sent = self.sent.wrapping_add(1) & 0xFFFF;
                sent.send(Event {
                    offset,
                    kind: NOTE_ON,
                    note: self.sent,
                    step: key.step + 12 * octave as i32,
                    pitch: key.pitch * (1 << octave) as f64,
                    velocity: key.velocity,
                });
                // A note of full length lasts until the next one starts.
                let length = params[LENGTH].clamp(0.05, 1.0) as f64;
                self.sounding = Some((self.sent, if length >= 1.0 { f64::MAX } else { length * step }));
                self.until = step;
            }
        }
        self.pass(to as f64 - at);
    }

    /// Lets so many frames go by.
    fn pass(&mut self, frames: f64) {
        self.until -= frames;
        if let Some((_, left)) = &mut self.sounding {
            *left -= frames;
        }
    }

    /// The key and the octave of the next note of the run.
    fn pick(&mut self, order: f32, octaves: usize) -> (Key, usize) {
        let keys = &self.keys[..self.count];
        let notes = keys.len() * octaves;
        let turn = self.played;
        self.played += 1;
        let place = if order == DOWN {
            notes - 1 - turn % notes
        } else if order == UP_AND_DOWN {
            // Up and back down again, without playing the top or the bottom twice.
            let round = (2 * notes).saturating_sub(2).max(1);
            let at = turn % round;
            if at < notes { at } else { round - at }
        } else if order == RANDOM {
            self.luck ^= self.luck << 13;
            self.luck ^= self.luck >> 17;
            self.luck ^= self.luck << 5;
            self.luck as usize % notes
        } else {
            turn % notes
        };
        let (which, octave) = (place % keys.len(), place / keys.len());
        if order == AS_PLAYED {
            return (keys[which], octave);
        }
        // The key that has `which` keys below it. Of two keys with the same note, the one
        // that went down first is the lower.
        let below = |key: &Key, at: usize| {
            keys.iter().enumerate().filter(|(i, other)| (other.step, *i) < (key.step, at)).count()
        };
        let key = keys.iter().enumerate().find(|(at, key)| below(key, *at) == which).unwrap().1;
        (*key, octave)
    }
}
