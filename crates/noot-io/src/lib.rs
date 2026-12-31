//! Everything that talks to the system: the sound card, in and out, and MIDI.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, SampleFormat};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

mod ears;
pub mod midi;
pub mod rt;
#[cfg(not(windows))]
mod window;
#[cfg(windows)]
#[path = "window_win.rs"]
mod window;

pub use ears::{AudioIn, input_devices};
pub use window::{PluginWindow, WindowEvent};
#[cfg(windows)]
pub use window::{hide_docked_windows, keys_to_main_window, main_window, open_as_dialogs, pump, set_main_window};

#[derive(Default)]
pub struct Stats {
    pub callbacks: AtomicU64,
    /// The most frames asked for in one callback.
    pub largest_block: AtomicU32,
    /// The longest a callback took, in thousandths of the time its block lasts.
    pub worst_load: AtomicU32,
    pub dropouts: AtomicU32,
    /// How many times the sound that comes in had a gap, or had to leave some out.
    pub gaps_in: AtomicU32,
    pub realtime: AtomicBool,
}

pub struct AudioDevice {
    device: cpal::Device,
    config: cpal::StreamConfig,
    format: SampleFormat,
    pub id: String,
    pub sample_rate: u32,
    channels: u16,
}

pub struct AudioOut {
    _stream: cpal::Stream,
    _input: Option<cpal::Stream>,
    pub stats: Arc<Stats>,
}

/// The most frames of sound that come in with one block. The rest of a longer one is silent.
const MOST_IN: usize = 8192;

fn text(e: cpal::Error) -> String {
    e.to_string()
}

/// The id and name of each sound card output.
pub fn output_devices() -> Result<Vec<(String, String)>, String> {
    let devices = cpal::default_host().output_devices().map_err(text)?;
    Ok(devices.filter_map(|d| Some((d.id().ok()?.to_string(), d.description().ok()?.name().to_string()))).collect())
}

impl AudioDevice {
    /// Opens an output for this many channels. `id` is one from `output_devices`, or None for the system default.
    pub fn open(id: Option<&str>, sample_rate: u32, frames: u32, channels: u16) -> Result<Self, String> {
        let host = cpal::default_host();
        let device = match id {
            Some(id) => {
                host.device_by_id(&id.parse().map_err(text)?).ok_or(format!("no sound card output called {id}"))?
            }
            None => host.default_output_device().ok_or("no sound card output found")?,
        };
        let id = device.id().map_err(text)?.to_string();
        let range = device
            .supported_output_configs()
            .map_err(text)?
            .filter(|c| c.channels() == channels && c.contains_rate(sample_rate))
            .filter(|c| matches!(c.sample_format(), SampleFormat::F32 | SampleFormat::I16))
            .min_by_key(|c| c.sample_format() != SampleFormat::F32)
            .ok_or(format!("{id} cannot play {channels} channels at {sample_rate} Hz"))?;
        let format = range.sample_format();
        let mut config = range.with_sample_rate(sample_rate).config();
        config.buffer_size = BufferSize::Fixed(frames);
        Ok(Self { device, config, format, id, sample_rate, channels })
    }

    /// Starts playing. `callback` fills each block (a sample for each channel in turn) on the
    /// audio thread. It is given what came in from `input` to go with it, left and right in turn.
    pub fn start(
        self,
        input: Option<AudioIn>,
        mut callback: impl FnMut(&[f32], &mut [f32]) + Send + 'static,
    ) -> Result<AudioOut, String> {
        let stats = Arc::new(Stats::default());
        let (input, mut ears) = input.map(|input| input.into_parts(stats.clone())).unzip();
        let mut heard = vec![0f32; 2 * MOST_IN];
        let (in_callback, in_error) = (stats.clone(), stats.clone());
        let (rate, channels) = (self.sample_rate as u64, self.channels as usize);
        // What the audio thread says in its first callback: -1 once it is real-time,
        // or its thread number if the system would not let it make itself so.
        let audio_thread = Arc::new(AtomicI32::new(0));
        let first_callback = audio_thread.clone();
        let mut started = false;
        let mut rest = rt::Rest::default();
        let mut run = move |out: &mut [f32]| {
            if !started {
                started = true;
                // On macOS the sound system calls from a thread that it has made real-time.
                let realtime = cfg!(target_os = "macos") || rt::promote();
                first_callback.store(if realtime { -1 } else { rt::thread_id() }, Relaxed);
            }
            rt::denormals_off();
            let start = Instant::now();
            let frames = out.len() / channels;
            let heard = match &mut ears {
                Some(ears) => {
                    let heard = &mut heard[..2 * frames.min(MOST_IN)];
                    ears.take(heard, midi::now());
                    &*heard
                }
                None => &[],
            };
            callback(heard, out);
            let frames = (frames as u64).max(1);
            in_callback.worst_load.fetch_max(load(start.elapsed().as_nanos() as u64, frames, rate), Relaxed);
            in_callback.largest_block.fetch_max(frames as u32, Relaxed);
            in_callback.callbacks.fetch_add(1, Relaxed);
            // Only Linux ends a program whose real-time thread never sleeps.
            if cfg!(target_os = "linux") {
                rest.now_and_then();
            }
        };
        let on_error = move |e: cpal::Error| match e.kind() {
            cpal::ErrorKind::Xrun => {
                in_error.dropouts.fetch_add(1, Relaxed);
            }
            _ => eprintln!("sound card: {e}"),
        };
        let stream = match self.format {
            SampleFormat::F32 => self.device.build_output_stream(
                self.config,
                move |out: &mut [f32], _: &cpal::OutputCallbackInfo| run(out),
                on_error,
                None,
            ),
            _ => {
                let mut mix = vec![0f32; 4096];
                let convert = move |out: &mut [i16], _: &cpal::OutputCallbackInfo| {
                    for part in out.chunks_mut(mix.len()) {
                        let mix = &mut mix[..part.len()];
                        run(mix);
                        to_i16(mix, part);
                    }
                };
                self.device.build_output_stream(self.config, convert, on_error, None)
            }
        }
        .map_err(text)?;
        stream.play().map_err(text)?;

        let played = Instant::now();
        while audio_thread.load(Relaxed) == 0 && played.elapsed() < Duration::from_secs(1) {
            std::thread::sleep(Duration::from_millis(1));
        }
        let realtime = match audio_thread.load(Relaxed) {
            0 => false,
            -1 => true,
            thread => rt::promote_through_realtimekit(thread),
        };
        let helpers = rt::promote_sound_server_threads();
        stats.realtime.store(realtime && helpers, Relaxed);
        Ok(AudioOut { _stream: stream, _input: input, stats })
    }
}

/// How long a callback took, in thousandths of the time its block lasts.
fn load(nanos: u64, frames: u64, rate: u64) -> u32 {
    (nanos * rate / (frames * 1_000_000)) as u32
}

fn to_i16(mix: &[f32], out: &mut [i16]) {
    for (out, x) in out.iter_mut().zip(mix) {
        *out = (x.clamp(-1.0, 1.0) * 32767.0) as i16;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_callback_that_takes_half_its_block_time_is_a_load_of_500() {
        // 240 frames at 48 kHz last 5 ms.
        assert_eq!(super::load(2_500_000, 240, 48_000), 500);
    }

    #[test]
    fn sound_for_a_16_bit_card_is_scaled_and_kept_in_range() {
        let mut out = [0i16; 5];
        super::to_i16(&[0.0, 0.5, -1.0, 1.0, 3.0], &mut out);
        assert_eq!(out, [0, 16383, -32767, 32767, 32767]);
    }
}
