//! The sound card, as the rest of the program sees it.

use assert_no_alloc::assert_no_alloc;
use noot_engine::{Crew, Engine};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    /// None is the system's default output.
    pub device: Option<String>,
    pub rate: u32,
    /// The block size asked of the sound card.
    pub frames: u32,
    /// Where sound comes in from. Off until the user chooses one, or adds the module that
    /// listens to it.
    pub input: Input,
    /// How long after it was played a sound comes back in, in milliseconds, where that has
    /// been measured.
    pub round_trip: Option<f32>,
    pub headphones: Headphones,
    /// How many processor cores make the sound.
    pub cores: usize,
}

/// Where the headphones are, for what the player hears and the audience does not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Headphones {
    #[default]
    Off,
    /// On outputs 3 and 4 of the sound card.
    Outputs,
    /// On a cable that splits an output of two sides: the song is on the left and the
    /// headphones are on the right, each in mono.
    Split,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Input {
    #[default]
    Off,
    /// The system's default.
    System,
    /// One of `Audio::inputs`, by its id.
    Device(String),
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            device: None,
            rate: 48_000,
            frames: 256,
            input: Input::Off,
            round_trip: None,
            headphones: Headphones::Off,
            cores: 1,
        }
    }
}

impl AudioSettings {
    /// How long one block lasts, in milliseconds. This is the delay the block size adds.
    pub fn delay_ms(&self) -> f64 {
        self.frames as f64 * 1000.0 / self.rate as f64
    }

    /// How long after it was played a sound comes back in, in milliseconds. Where it has not
    /// been measured it is worked out: two blocks on the way out and two on the way in, as
    /// it is with PipeWire.
    pub fn round_trip_ms(&self) -> f64 {
        self.round_trip.map_or(4.0 * self.delay_ms(), f64::from)
    }
}

/// The most frames that are made at once for the headphones. A longer block is made in parts.
const PART: usize = 1024;
/// The song fades out of the headphones, and back in, over about this many frames.
const FADE: f32 = 1000.0;

/// What the sound card plays: the song, and what is heard on the headphones.
pub struct Sound {
    song: Engine,
    cue: Engine,
    headphones: Headphones,
    rate: f64,
    /// The headphones have what is listened to by itself, and not the song with it.
    alone: Arc<AtomicBool>,
    /// How much of the song is heard on the headphones.
    share: f32,
    made: [Box<[f32]>; 2],
}

/// Sets up a thread that helps to make the sound as the thread of the sound card is set up.
/// False where the system does not give it real-time priority.
fn ready_for_sound() -> bool {
    use noot_io::rt;
    rt::denormals_off();
    rt::promote() || rt::promote_through_realtimekit(rt::thread_id())
}

impl Sound {
    #[allow(clippy::disallowed_macros)]
    pub(crate) fn new(mut song: Engine, cue: Engine, alone: Arc<AtomicBool>, settings: &AudioSettings) -> Self {
        if settings.cores > 1 {
            song.set_crew(Crew::new(settings.cores - 1, ready_for_sound));
        }
        let made = [0, 1].map(|_| vec![0.0; 2 * PART].into());
        Self { song, cue, headphones: settings.headphones, rate: settings.rate as f64, alone, share: 1.0, made }
    }

    /// How many channels of the sound card it fills.
    pub fn channels(&self) -> usize {
        if self.headphones == Headphones::Outputs { 4 } else { 2 }
    }

    /// Fills a block of the sound card, which has `channels` values for each frame. `heard` is
    /// what came in, left and right in turn, and `now` when the block starts, in nanoseconds
    /// on the clock that MIDI notes are timed by.
    pub fn process_at(&mut self, heard: &[f32], out: &mut [f32], now: u64) {
        if self.headphones == Headphones::Off {
            return self.song.process_at(heard, out, now);
        }
        let channels = self.channels();
        for (n, out) in out.chunks_mut(PART * channels).enumerate() {
            let frames = out.len() / channels;
            let heard = heard.get(2 * n * PART..).unwrap_or(&[]);
            let heard = &heard[..heard.len().min(2 * frames)];
            let [song, phones] = &mut self.made;
            let (song, phones) = (&mut song[..2 * frames], &mut phones[..2 * frames]);
            self.song.process_at(heard, song, now + ((n * PART) as f64 / self.rate * 1e9) as u64);
            self.cue.follow(&self.song);
            self.cue.process(phones);
            let wanted = if self.alone.load(Relaxed) { 0.0 } else { 1.0 };
            let sides = song.as_chunks::<2>().0.iter().zip(phones.as_chunks::<2>().0);
            for (out, (song, phones)) in out.chunks_exact_mut(channels).zip(sides) {
                self.share += (wanted - self.share).clamp(-1.0 / FADE, 1.0 / FADE);
                let phones = [0, 1].map(|side| phones[side] + song[side] * self.share);
                match self.headphones {
                    Headphones::Split => out.copy_from_slice(&[song, &phones].map(|both| (both[0] + both[1]) / 2.0)),
                    _ => (out[0], out[1], out[2], out[3]) = (song[0], song[1], phones[0], phones[1]),
                }
            }
        }
    }
}

/// How the sound card is doing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioState {
    /// The output in use. Empty when there is none.
    pub device: String,
    /// The input in use, or why there is none although one was asked for. None where the
    /// input is off.
    pub input: Option<Result<String, String>>,
    /// How many times the sound that comes in had a gap.
    pub gaps_in: u32,
    /// The most frames the sound card has asked for at once.
    pub block: u32,
    /// The longest a block took to make, as a share of the time it lasts.
    pub load: f32,
    pub dropouts: u32,
    pub realtime: bool,
}

pub trait Audio {
    /// The id and name of each output.
    fn devices(&self) -> Vec<(String, String)>;
    /// The id and name of each input.
    fn inputs(&self) -> Vec<(String, String)>;
    /// Stops what was playing, and plays `sound` with these settings.
    fn start(&mut self, settings: &AudioSettings, sound: Sound) -> Result<(), String>;
    fn state(&self) -> AudioState;
}

/// A real sound card.
#[derive(Default)]
pub struct SoundCard {
    out: Option<(String, noot_io::AudioOut)>,
    input: Option<Result<String, String>>,
}

impl Audio for SoundCard {
    fn devices(&self) -> Vec<(String, String)> {
        noot_io::output_devices().unwrap_or_default()
    }

    fn inputs(&self) -> Vec<(String, String)> {
        noot_io::input_devices().unwrap_or_default()
    }

    fn start(&mut self, settings: &AudioSettings, mut sound: Sound) -> Result<(), String> {
        self.out = None;
        let (id, channels) = (settings.device.as_deref(), sound.channels() as u16);
        let device = noot_io::AudioDevice::open(id, settings.rate, settings.frames, channels)?;
        let id = device.id.clone();
        // Without its input, the rest of the program plays on.
        let open = |id: Option<&str>| Some(noot_io::AudioIn::open(id, settings.rate, settings.frames));
        let input = match &settings.input {
            Input::Off => None,
            Input::System => open(None),
            Input::Device(id) => open(Some(id)),
        };
        self.input = input.as_ref().map(|input| input.as_ref().map(|input| input.id.clone()).map_err(String::clone));
        // In a debug build of the program, an allocation in here stops it at once.
        // The block is timed on the clock that MIDI notes are timed by as they arrive.
        let play = move |heard: &[f32], block: &mut [f32]| {
            assert_no_alloc(|| sound.process_at(heard, block, noot_io::midi::now()))
        };
        self.out = Some((id, device.start(input.and_then(Result::ok), play)?));
        Ok(())
    }

    fn state(&self) -> AudioState {
        let Some((device, out)) = &self.out else { return AudioState::default() };
        AudioState {
            device: device.clone(),
            input: self.input.clone(),
            gaps_in: out.stats.gaps_in.load(Relaxed),
            block: out.stats.largest_block.load(Relaxed),
            load: out.stats.worst_load.load(Relaxed) as f32 / 1000.0,
            dropouts: out.stats.dropouts.load(Relaxed),
            realtime: out.stats.realtime.load(Relaxed),
        }
    }
}

/// No sound card: the engine makes sound when it is asked to. For rendering to a file, and for tests.
#[derive(Clone, Default)]
pub struct Offline {
    sound: Arc<Mutex<Option<Sound>>>,
    input: bool,
}

impl Offline {
    /// The next `frames` of sound, left and right samples in turn.
    pub fn render(&self, frames: usize) -> Vec<f32> {
        noot_engine::offline::render(&mut self.sound.lock().unwrap().as_mut().expect(STARTED).song, frames, 256)
    }

    /// The next `frames` as the sound card gets them: a value for each of its channels in turn.
    pub fn with_headphones(&self, frames: usize) -> Vec<f32> {
        let mut sound = self.sound.lock().unwrap();
        let sound = sound.as_mut().expect(STARTED);
        let mut out = vec![0.0; frames * sound.channels()];
        for (n, block) in out.chunks_mut(256 * sound.channels()).enumerate() {
            sound.process_at(&[], block, n as u64);
        }
        out
    }

    /// One block of `frames`, which starts at `now` nanoseconds on the clock that MIDI notes
    /// are timed by.
    pub fn block_at(&self, frames: usize, now: u64) -> Vec<f32> {
        let mut out = vec![0.0; frames * 2];
        self.sound.lock().unwrap().as_mut().expect(STARTED).song.process_at(&[], &mut out, now);
        out
    }

    /// The sound that goes out while this comes in, both left and right samples in turn.
    pub fn with(&self, sound_in: &[f32]) -> Vec<f32> {
        let mut sound = self.sound.lock().unwrap();
        let sound = sound.as_mut().expect(STARTED);
        let mut out = vec![0.0; sound_in.len()];
        for (sound_in, out) in sound_in.chunks(512).zip(out.chunks_mut(512)) {
            sound.song.process_with(sound_in, out);
        }
        out
    }
}

const STARTED: &str = "the engine has been started";

impl Audio for Offline {
    fn devices(&self) -> Vec<(String, String)> {
        vec![("none".into(), "No sound card".into())]
    }

    fn inputs(&self) -> Vec<(String, String)> {
        vec![("none".into(), "No sound card".into())]
    }

    fn start(&mut self, settings: &AudioSettings, sound: Sound) -> Result<(), String> {
        self.input = settings.input != Input::Off;
        *self.sound.lock().unwrap() = Some(sound);
        Ok(())
    }

    fn state(&self) -> AudioState {
        AudioState { device: "none".into(), input: self.input.then(|| Ok("none".into())), ..Default::default() }
    }
}
