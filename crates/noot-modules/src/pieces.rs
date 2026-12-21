use noot_module_api::*;

/// A join between two pieces of sound is faded over this long, so that it never clicks.
pub const JOIN_MS: f32 = 1.0;

/// Cuts the time of the song into pieces of one length, counted from its start. With the
/// length held in beats, the pieces start on the beat whatever the tempo does, and where the
/// length is changed while the song plays.
pub struct Pieces {
    beats: f64,
    tempo: f64,
    /// The beats that one frame lasts, for each beat a minute.
    step: f64,
}

impl Pieces {
    pub fn new(rate: f64) -> Self {
        Self { beats: 0.0, tempo: 120.0, step: 1.0 / (60.0 * rate) }
    }

    /// Takes up where the song has got to and its tempo, where the program says. True where
    /// it did.
    pub fn follow(&mut self, events: &[Event]) -> bool {
        let told = events.iter().rfind(|event| event.kind == SONG_AT || event.kind == TEMPO_AT);
        if let Some(at) = told {
            (self.beats, self.tempo) = (at.pitch, at.velocity as f64);
        }
        told.is_some()
    }

    /// The number of the piece that this frame is in, and how far into the piece it is, in
    /// frames. Pieces last `ms`.
    pub fn at(&self, ms: f32) -> (u64, u64) {
        let length = ms as f64 * self.tempo / 60_000.0;
        // A hair further on, so that a frame that is on a line is not counted as just before it.
        let turns = self.beats / length + 1e-6;
        (turns as u64, (turns.fract() * length / (self.tempo * self.step)) as u64)
    }

    /// On to the next frame.
    pub fn step(&mut self) {
        self.beats += self.tempo * self.step;
    }
}
