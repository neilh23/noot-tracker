//! Sound that comes in from the sound card. The system hands it over on a thread of its own.
//! It waits in a ring until the thread that makes the sound that goes out asks for it, so
//! that the program works on both in one go.

use crate::{Stats, rt, text};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, SampleFormat};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// The id and name of each sound card input.
pub fn input_devices() -> Result<Vec<(String, String)>, String> {
    let devices = cpal::default_host().input_devices().map_err(text)?;
    Ok(devices.filter_map(|d| Some((d.id().ok()?.to_string(), d.description().ok()?.name().to_string()))).collect())
}

/// An input that is open.
pub struct AudioIn {
    _stream: cpal::Stream,
    pub id: String,
    ring: rtrb::Consumer<[f32; 2]>,
    came: Arc<AtomicU64>,
    rate: u32,
}

impl AudioIn {
    /// Opens an input. `id` is one from `input_devices`, or None for the system default. An
    /// input with one channel comes in on both sides.
    pub fn open(id: Option<&str>, sample_rate: u32, frames: u32) -> Result<Self, String> {
        let host = cpal::default_host();
        let device = match id {
            Some(id) => {
                host.device_by_id(&id.parse().map_err(text)?).ok_or(format!("no sound card input called {id}"))?
            }
            None => host.default_input_device().ok_or("no sound card input found")?,
        };
        let id = device.id().map_err(text)?.to_string();
        let range = device
            .supported_input_configs()
            .map_err(text)?
            .filter(|c| c.contains_rate(sample_rate) && c.channels() > 0)
            .filter(|c| matches!(c.sample_format(), SampleFormat::F32 | SampleFormat::I16))
            .min_by_key(|c| (c.channels().abs_diff(2), c.sample_format() != SampleFormat::F32))
            .ok_or(format!("{id} cannot record at {sample_rate} Hz"))?;
        let (format, channels) = (range.sample_format(), range.channels() as usize);
        let mut config = range.with_sample_rate(sample_rate).config();
        config.buffer_size = BufferSize::Fixed(frames);

        let (mut sender, ring) = rtrb::RingBuffer::new(sample_rate as usize);
        let came = Arc::new(AtomicU64::new(0));
        let (mut started, comes) = (false, came.clone());
        // Where the ring is full, nobody is asking for the sound, and it is lost.
        let mut send = move |sound: &mut dyn Iterator<Item = f32>| {
            if !std::mem::replace(&mut started, true) {
                rt::promote();
            }
            while let Some(left) = sound.next() {
                let right = if channels > 1 { sound.next().unwrap_or(left) } else { left };
                (2..channels).for_each(|_| _ = sound.next());
                let _ = sender.push([left, right]);
            }
            comes.store(crate::midi::now(), Relaxed);
        };
        let on_error = |e: cpal::Error| {
            if e.kind() != cpal::ErrorKind::Xrun {
                eprintln!("sound card input: {e}");
            }
        };
        let stream = match format {
            SampleFormat::F32 => device.build_input_stream(
                config,
                move |sound: &[f32], _: &cpal::InputCallbackInfo| send(&mut sound.iter().copied()),
                on_error,
                None,
            ),
            _ => device.build_input_stream(
                config,
                move |sound: &[i16], _: &cpal::InputCallbackInfo| send(&mut sound.iter().map(|x| *x as f32 / 32768.0)),
                on_error,
                None,
            ),
        }
        .map_err(text)?;
        stream.play().map_err(text)?;
        Ok(Self { _stream: stream, id, ring, came, rate: sample_rate })
    }

    pub(crate) fn into_parts(self, stats: Arc<Stats>) -> (cpal::Stream, Ears) {
        (self._stream, Ears { ring: self.ring, came: self.came, rate: self.rate, flowing: false, stats })
    }
}

/// The end of the ring where the sound is asked for.
pub(crate) struct Ears {
    ring: rtrb::Consumer<[f32; 2]>,
    /// When the last of it came in.
    came: Arc<AtomicU64>,
    rate: u32,
    /// Enough has come in to go on with.
    flowing: bool,
    stats: Arc<Stats>,
}

impl Ears {
    /// Fills `out` (left and right samples in turn) with what came in next. `now` is the
    /// time, on the clock that `came` is told by.
    pub fn take(&mut self, out: &mut [f32], now: u64) {
        let wanted = out.len() / 2;
        let there = self.ring.slots();
        // The two threads take turns, and which of them is first is settled when they start.
        // Where a block has only just come in, it is kept in hand for the next time. Where it
        // came in right after the last time, it is used now: the next one is on its way. So
        // what is heard is as old either way, and the delay is the same at every start.
        let age = now.saturating_sub(self.came.load(Relaxed)) as f64 * self.rate as f64 / 1e9;
        let ready = if age < wanted as f64 / 2.0 { 2 * wanted } else { wanted };
        // Silence until there is enough, and again after a gap.
        let gap = self.flowing && there < wanted;
        if gap || (!self.flowing && there < ready) {
            self.flowing = false;
            self.stats.gaps_in.fetch_add(gap as u32, Relaxed);
            return out.fill(0.0);
        }
        // Too much, where the clocks of two sound cards have drifted apart: the rest of it is
        // left out, so that what is heard is never far behind.
        if !self.flowing || there > 6 * wanted {
            self.stats.gaps_in.fetch_add(self.flowing as u32, Relaxed);
            self.skip(there - ready);
            self.flowing = true;
        }
        let chunk = self.ring.read_chunk(wanted).expect("there is that much");
        let (first, second) = chunk.as_slices();
        out.as_chunks_mut::<2>().0.iter_mut().zip(first.iter().chain(second)).for_each(|(out, frame)| *out = *frame);
        chunk.commit_all();
    }

    fn skip(&mut self, frames: usize) {
        self.ring.read_chunk(frames).expect("there is that much").commit_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: usize = 64;

    /// A ring that a second of sound has been counted into: frame 5 is 5 on both sides.
    struct Rig {
        sender: rtrb::Producer<[f32; 2]>,
        ears: Ears,
        sent: usize,
        now: u64,
    }

    fn rig() -> Rig {
        let (sender, ring) = rtrb::RingBuffer::new(48_000);
        let ears = Ears { ring, came: Arc::default(), rate: 48_000, flowing: false, stats: Arc::default() };
        Rig { sender, ears, sent: 0, now: 0 }
    }

    impl Rig {
        fn send(&mut self, frames: usize) {
            for _ in 0..frames {
                self.sender.push([self.sent as f32; 2]).unwrap();
                self.sent += 1;
            }
            self.ears.came.store(self.now, Relaxed);
        }

        /// Time goes by: this many tenths of a block.
        fn wait(&mut self, tenths: u64) {
            self.now += tenths * BLOCK as u64 * 1_000_000_000 / 48_000 / 10;
        }

        /// The first frame of the next block, and whether the block goes on from it.
        fn take(&mut self) -> (f32, bool) {
            let mut out = [0.0; 2 * BLOCK];
            self.ears.take(&mut out, self.now);
            let on = (0..BLOCK).all(|i| out[2 * i] == out[0] + i as f32 && out[2 * i + 1] == out[2 * i]);
            (out[0], on)
        }

        fn gaps(&self) -> u32 {
            self.ears.stats.gaps_in.load(Relaxed)
        }
    }

    #[test]
    fn nothing_is_heard_until_two_blocks_have_come_in_and_then_all_of_it() {
        let mut rig = rig();
        rig.send(BLOCK);
        assert_eq!(rig.take(), (0.0, false), "silence");
        rig.send(BLOCK);
        for n in 0..100 {
            assert_eq!(rig.take(), ((n * BLOCK) as f32, true));
            rig.send(BLOCK);
        }
        assert_eq!(rig.gaps(), 0);
    }

    #[test]
    fn what_is_heard_is_as_old_whichever_of_the_two_threads_is_first() {
        // The input is first: each block comes in just before one is asked for.
        let mut first = rig();
        for _ in 0..10 {
            first.send(BLOCK);
            first.wait(1);
            first.take();
            first.wait(9);
        }
        // The input is second: each block comes in just after one was asked for.
        let mut second = rig();
        for _ in 0..10 {
            second.take();
            second.wait(1);
            second.send(BLOCK);
            second.wait(9);
        }
        first.send(BLOCK);
        assert_eq!(first.take(), ((9 * BLOCK) as f32, true));
        assert_eq!(second.take(), ((9 * BLOCK) as f32, true));
        assert_eq!((first.gaps(), second.gaps()), (0, 0));
    }

    #[test]
    fn a_block_that_comes_late_once_is_not_heard_as_a_gap() {
        let mut rig = rig();
        rig.send(2 * BLOCK);
        assert_eq!(rig.take(), (0.0, true));
        assert_eq!(rig.take(), (BLOCK as f32, true), "what is in hand fills in");
        rig.send(2 * BLOCK);
        assert_eq!((rig.take(), rig.gaps()), (((2 * BLOCK) as f32, true), 0));
    }

    #[test]
    fn a_gap_is_silence_and_is_counted_once() {
        let mut rig = rig();
        rig.send(2 * BLOCK);
        (0..2).for_each(|_| assert!(rig.take().1));
        (0..5).for_each(|_| assert_eq!(rig.take(), (0.0, false)));
        assert_eq!(rig.gaps(), 1);
        rig.send(2 * BLOCK);
        assert_eq!(rig.take(), ((2 * BLOCK) as f32, true), "it goes on with what comes next");
    }

    #[test]
    fn where_too_much_waits_it_goes_on_with_the_newest() {
        let mut rig = rig();
        rig.send(2 * BLOCK);
        assert!(rig.take().1);
        rig.send(20 * BLOCK);
        assert_eq!(rig.take(), ((20 * BLOCK) as f32, true), "two blocks behind what came last");
        assert_eq!(rig.gaps(), 1);
    }
}
