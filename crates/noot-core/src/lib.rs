pub type Tick = i64;

/// 720 720 x 256: divides exactly by every rows-per-beat from 1 to 16 and by the 256 delay steps.
pub const TICKS_PER_BEAT: Tick = 184_504_320;

pub const fn row_ticks(rows_per_beat: u32) -> Tick {
    TICKS_PER_BEAT / rows_per_beat as Tick
}

const FRAC: u32 = 32;

/// Song position in ticks, as a whole number of 2^-32 ticks, so that the frame an event
/// lands on does not depend on how the frames are grouped into chunks.
pub struct SongClock {
    lo: i128,
    step: i128,
    /// Where the last chunk ended, after a change of tempo: the next one starts there.
    from: Option<Tick>,
}

/// The ticks covered by one chunk: `first..end`.
pub struct ChunkTicks {
    pub first: Tick,
    pub end: Tick,
    lo: i128,
    step: i128,
}

impl SongClock {
    pub fn new(tempo: f64, sample_rate: f64) -> Self {
        let step = (tempo / 60.0 * TICKS_PER_BEAT as f64 / sample_rate * (1u64 << FRAC) as f64).round() as i128;
        // Half a frame early, so an event goes to the nearest frame.
        Self { lo: -(step / 2), step, from: None }
    }

    /// The position stays where it is.
    pub fn set_tempo(&mut self, tempo: f64, sample_rate: f64) {
        let step = Self::new(tempo, sample_rate).step;
        // Half a frame is longer or shorter now. The next chunk still starts at the tick the
        // last one ended at, so that no tick is left out and none comes twice.
        self.from.get_or_insert(ceil_tick(self.lo));
        // Still half a frame early, at the new length of a frame.
        self.lo += self.step / 2 - step / 2;
        self.step = step;
    }

    /// The next frame is the one `tick` falls on.
    pub fn set_position(&mut self, tick: Tick) {
        self.lo = ((tick as i128) << FRAC) - self.step / 2;
        self.from = None;
    }

    /// Where the next frame is in the song. A change of tempo does not move it.
    pub fn position(&self) -> Tick {
        ceil_tick(self.lo + self.step / 2)
    }

    /// Where the frame that is this many frames on is in the song, in ticks and parts of a tick.
    pub fn position_in(&self, frames: usize) -> f64 {
        (self.lo + self.step / 2 + frames as i128 * self.step) as f64 / (1i128 << FRAC) as f64
    }

    /// How many frames until `position` reaches `tick`. 0 or less once it has.
    pub fn frames_to(&self, tick: Tick) -> i64 {
        ((((tick - 1) as i128) << FRAC) - self.lo - self.step / 2).div_euclid(self.step) as i64 + 1
    }

    /// How many frames from now `tick` falls on. Less than 0 once it has gone by.
    pub fn frames_until(&self, tick: Tick) -> i64 {
        (((tick as i128) << FRAC) - self.lo).div_euclid(self.step) as i64
    }

    pub fn advance(&mut self, frames: usize) -> ChunkTicks {
        let lo = self.lo;
        self.lo += frames as i128 * self.step;
        let first = self.from.take().unwrap_or(ceil_tick(lo));
        ChunkTicks { first, end: ceil_tick(self.lo), lo, step: self.step }
    }
}

impl ChunkTicks {
    /// Frame inside the chunk for a tick in `first..end`. A tick that a slower tempo has put
    /// just before the chunk is on its first frame.
    pub fn offset(&self, tick: Tick) -> u32 {
        ((((tick as i128) << FRAC) - self.lo).max(0) / self.step) as u32
    }
}

fn ceil_tick(x: i128) -> Tick {
    -((-x) >> FRAC) as Tick
}

/// Recorded sound, whole in memory: `channels` runs of equal length, one channel after another.
#[derive(Debug, PartialEq)]
pub struct Sample {
    pub channels: u32,
    pub rate: f64,
    /// How many bits each number takes in a file: 8, 16 or 24 for whole numbers, and 32 for
    /// floating point.
    pub bits: u32,
    pub data: Vec<f32>,
    /// What a plugin keeps of its own: a project stores that as it does its samples. It is
    /// empty for recorded sound.
    pub state: Vec<u8>,
}

impl Sample {
    pub fn frames(&self) -> usize {
        self.data.len() / self.channels.max(1) as usize
    }
}

/// Notes are stored as steps of a tuning, not as the 12 note names.
pub type Step = i32;

pub struct Tuning {
    pub steps_per_octave: u32,
    pub reference_step: Step,
    pub reference_hz: f64,
}

impl Tuning {
    /// 12 steps to the octave. Step 69 is the A above middle C (step 60).
    pub const fn twelve(master_hz: f64) -> Self {
        Self { steps_per_octave: 12, reference_step: 69, reference_hz: master_hz }
    }

    pub fn hz(&self, step: Step) -> f64 {
        self.reference_hz * 2f64.powf((step - self.reference_step) as f64 / self.steps_per_octave as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_beat_divides_exactly_by_every_rows_per_beat_and_delay_step() {
        for rows in 1..=16 {
            assert_eq!(TICKS_PER_BEAT % rows, 0, "{rows} rows per beat");
        }
        assert_eq!(TICKS_PER_BEAT % 256, 0);
        assert_eq!(row_ticks(7) * 7, TICKS_PER_BEAT);
    }

    /// The frame each tick (in rising order) lands on, when the clock is advanced `chunk` frames at a time.
    fn frames_of(ticks: &[Tick], tempo: f64, sample_rate: f64, chunk: usize) -> Vec<usize> {
        let mut clock = SongClock::new(tempo, sample_rate);
        let mut out = Vec::new();
        let mut frame = 0;
        while out.len() < ticks.len() {
            let c = clock.advance(chunk);
            while out.len() < ticks.len() && ticks[out.len()] < c.end {
                let tick = ticks[out.len()];
                assert!(tick >= c.first, "tick {tick} was skipped");
                out.push(frame + c.offset(tick) as usize);
            }
            frame += chunk;
        }
        out
    }

    #[test]
    fn beats_land_on_exact_frames() {
        // 120 beats a minute at 48 kHz is 24 000 frames to the beat.
        let beats: Vec<Tick> = (0..2000).map(|b| b * TICKS_PER_BEAT).collect();
        let expected: Vec<usize> = (0..2000).map(|b| b * 24_000).collect();
        assert_eq!(frames_of(&beats, 120.0, 48_000.0, 64), expected);
    }

    #[test]
    fn sevens_go_to_the_nearest_frame() {
        let ticks: Vec<Tick> = (0..700).map(|i| i * row_ticks(7)).collect();
        let expected: Vec<usize> = (0..700).map(|i| (i as f64 * 24_000.0 / 7.0).round() as usize).collect();
        assert_eq!(frames_of(&ticks, 120.0, 48_000.0, 64), expected);
    }

    #[test]
    fn chunk_size_does_not_move_an_event() {
        let ticks: Vec<Tick> = (0..500).map(|i| i * row_ticks(7) + i * 1001).collect();
        let reference = frames_of(&ticks, 133.7, 44_100.0, 1);
        for chunk in [7, 37, 64] {
            assert_eq!(frames_of(&ticks, 133.7, 44_100.0, chunk), reference, "chunk {chunk}");
        }
    }

    #[test]
    fn a_tempo_change_or_a_jump_takes_effect_from_the_next_frame() {
        let mut clock = SongClock::new(120.0, 48_000.0);
        clock.advance(24_000);
        clock.set_tempo(60.0, 48_000.0);
        let beat_2 = clock.advance(48_000 + 1);
        assert_eq!(beat_2.offset(2 * TICKS_PER_BEAT), 48_000, "the second beat now takes a whole second");

        clock.set_position(8 * TICKS_PER_BEAT);
        let chunk = clock.advance(64);
        assert!((chunk.first..chunk.end).contains(&(8 * TICKS_PER_BEAT)));
        assert_eq!(chunk.offset(8 * TICKS_PER_BEAT), 0);
    }

    #[test]
    fn a_change_of_tempo_leaves_no_tick_out_and_brings_none_twice() {
        for (old, new) in [(130.0, 110.0), (110.0, 130.0), (200.0, 60.0), (60.0, 200.0), (97.3, 61.9)] {
            for frames in [1, 7, 64, 1000, 22_154] {
                let mut clock = SongClock::new(old, 48_000.0);
                let before = clock.advance(frames);
                clock.set_tempo(new, 48_000.0);
                // The tempo can be set again before the next chunk, as an outside clock does.
                clock.set_tempo(new, 48_000.0);
                let after = clock.advance(64);
                assert_eq!(after.first, before.end, "{old} to {new} after {frames} frames");
                assert_eq!(after.offset(after.first), 0, "{old} to {new} after {frames} frames");
                assert!(after.end > after.first);
                assert_eq!(clock.advance(64).first, after.end);
            }
        }
    }

    #[test]
    fn twelve_note_tuning() {
        let t = Tuning::twelve(440.0);
        assert_eq!(t.hz(69), 440.0);
        assert_eq!(t.hz(81), 880.0);
        assert!((t.hz(60) - 261.6256).abs() < 1e-3);
    }

    #[test]
    fn a_tuning_need_not_have_twelve_steps() {
        let t = Tuning { steps_per_octave: 19, reference_step: 0, reference_hz: 100.0 };
        assert!((t.hz(19) - 200.0).abs() < 1e-9);
        let semitone = 2f64.powf(1.0 / 12.0);
        assert!(t.hz(1) / t.hz(0) < semitone);
    }
}
