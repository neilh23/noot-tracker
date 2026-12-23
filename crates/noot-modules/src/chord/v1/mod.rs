use noot_module_api::*;

/// The most keys that can be held at once. One more is not taken.
const KEYS: usize = 16;
/// The most notes a chord has.
const NOTES: usize = 4;

pub const CHORD: usize = 0;
pub const INVERSION: usize = 1;

pub const MAJOR: f32 = 0.0;
pub const MINOR: f32 = 1.0;
pub const SEVENTH: f32 = 8.0;
pub const FIFTH: f32 = 9.0;

/// The notes of each chord, in steps above the note that is played.
const CHORDS: [&[i32]; 11] = [
    &[0, 4, 7],
    &[0, 3, 7],
    &[0, 3, 6],
    &[0, 4, 8],
    &[0, 2, 7],
    &[0, 5, 7],
    &[0, 4, 7, 11],
    &[0, 3, 7, 10],
    &[0, 4, 7, 10],
    &[0, 7],
    &[0, 12],
];
const NAMES: [Str; 11] = [
    Str::new("major"),
    Str::new("minor"),
    Str::new("diminished"),
    Str::new("augmented"),
    Str::new("sus 2"),
    Str::new("sus 4"),
    Str::new("major 7th"),
    Str::new("minor 7th"),
    Str::new("7th"),
    Str::new("fifth"),
    Str::new("octave"),
];
const INVERSIONS: [Str; 4] = [Str::new("root"), Str::new("first"), Str::new("second"), Str::new("third")];

/// A key that is held, and the notes that were sent for it.
#[derive(Clone, Copy, Default)]
struct Key {
    note: u32,
    sent: [u32; NOTES],
    count: usize,
}

/// Plays a chord for each note it is played: it sends the notes of the chord along its
/// note links. It makes no sound.
pub struct Chord {
    keys: [Key; KEYS],
    count: usize,
    /// Counts the notes that are sent, so that each has a number of its own.
    sent: u32,
}

impl Module for Chord {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.chord", "Chord generator")
        .params(&[Param::switch("chord", &NAMES, 0), Param::switch("inversion", &INVERSIONS, 0)]);
    const HELP: Help = Help::new(
        "Plays a chord for each note it is played. It makes no sound: draw a note link from it to the module it \
         is to play, or to several. Play it from its own pattern or from the keys. The note that is played \
         is the root of the chord. The chord is the same for every note: it does not follow the key or the \
         chords of the song.",
        &[
            Str::new("Which chord is built on each note."),
            Str::new(
                "Which note of the chord is the lowest. Root: the note that is played. First: the note that is \
                 played goes up an octave, so the next note of the chord is the lowest. Second and third take \
                 up one more note each.",
            ),
        ],
    );

    const LISTING: Listing = Listing::new(group::NOTES);

    fn new() -> Self {
        Self { keys: [Key::default(); KEYS], count: 0, sent: 0 }
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let chord = CHORDS[(p.params[CHORD].round() as usize).min(CHORDS.len() - 1)];
        let inversion = p.params[INVERSION].round() as usize % chord.len();
        for e in p.events {
            match e.kind {
                NOTE_ON if self.count < KEYS => {
                    let mut key = Key { note: e.note, sent: [0; NOTES], count: chord.len() };
                    for (n, above) in chord.iter().enumerate() {
                        // The notes under the inversion go up an octave.
                        let above = above + if n < inversion { 12 } else { 0 };
                        self.sent = self.sent.wrapping_add(1) & 0xFFFF;
                        key.sent[n] = self.sent;
                        p.sent.send(Event {
                            note: self.sent,
                            step: e.step + above,
                            pitch: e.pitch * 2f64.powf(above as f64 / 12.0),
                            ..*e
                        });
                    }
                    self.keys[self.count] = key;
                    self.count += 1;
                }
                // What is done to a note that is held is done to each note of its chord.
                NOTE_OFF | NOTE_CUT | NOTE_VOLUME | NOTE_PAN => {
                    let Some(at) = self.keys[..self.count].iter().position(|key| key.note == e.note) else { continue };
                    let key = self.keys[at];
                    for note in &key.sent[..key.count] {
                        p.sent.send(Event { note: *note, ..*e });
                    }
                    if e.kind == NOTE_OFF || e.kind == NOTE_CUT {
                        self.keys.copy_within(at + 1..self.count, at);
                        self.count -= 1;
                    }
                }
                ALL_NOTES_OFF => {
                    for key in &self.keys[..self.count] {
                        for note in &key.sent[..key.count] {
                            p.sent.send(Event {
                                kind: NOTE_OFF,
                                note: *note,
                                step: 0,
                                pitch: 0.0,
                                velocity: 0.0,
                                ..*e
                            });
                        }
                    }
                    self.count = 0;
                }
                _ => {}
            }
        }
    }
}
