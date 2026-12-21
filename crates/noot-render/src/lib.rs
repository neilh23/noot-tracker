//! Song to file: the offline pass, the finishing steps and the writers.

mod notes;
mod stems;

use noot_core::{Sample, SongClock, Tick};
use noot_doc::{ChangeTo, Document};
use noot_module_api::ModuleTable;
use std::f32::consts::PI;
use std::path::Path;
use std::sync::Arc;

pub use notes::{HeardNote, notes};
pub use stems::{Stem, alone, players, render_stems, stems};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Format {
    Wav,
    /// Smaller than wav, and nothing is lost. 16 or 24 bit.
    Flac,
    /// Much smaller, and a little is lost. It has no bit depth.
    Ogg,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Depth {
    Bits16,
    Bits24,
    Float32,
}

/// What may ring on after the end of what is rendered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tail {
    /// The longest it may last.
    pub seconds: f64,
    /// Fade it out, from full where the song ends to silence at the limit.
    pub fade: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// The stretch of the song to render, in ticks.
    pub range: (Tick, Tick),
    pub rate: u32,
    pub tail: Option<Tail>,
    /// End the file where the sound ends.
    pub trim: bool,
    /// Mix the tail of the end into the start, for a sample that goes round without a join.
    /// The file is then exactly as long as the range: it is not trimmed or faded.
    pub seamless: bool,
    /// Make it as loud as it can be without clipping.
    pub normalise: bool,
    pub format: Format,
    pub depth: Depth,
    /// A very quiet noise that hides the steps of 16 and 24 bit numbers.
    pub dither: bool,
}

#[derive(Debug, PartialEq)]
pub enum Error {
    /// Whoever was told of the progress asked for the render to stop.
    Stopped,
    Failed(String),
}

/// What was written.
#[derive(Debug, PartialEq)]
pub struct Rendered {
    pub frames: usize,
    /// The loudest sample, before it was made into the numbers of the file. 1 is full level.
    pub peak: f32,
}

/// Frames of silence played before the song starts, while the engine fades the project in.
const WARM_UP: usize = 2048;
const BLOCK: usize = 1024;
/// Quieter than this is silence: 90 dB below full level.
const SILENCE: f32 = 0.00003;
/// The fade at the very end of a trimmed file.
const END_FADE_MS: usize = 5;

/// How many frames a stretch of the song lasts, with every change of tempo on the way.
pub fn frames_between(doc: &Document, (from, to): (Tick, Tick), rate: f64) -> usize {
    let mut clock = SongClock::new(doc.tempo_at(from), rate);
    clock.set_position(from);
    let mut frames = 0;
    for change in doc.changes.iter().filter(|change| from < change.tick && change.tick < to) {
        if let ChangeTo::Tempo(tempo) = change.to {
            let until = clock.frames_to(change.tick).max(0) as usize;
            clock.advance(until);
            clock.set_tempo(tempo, rate);
            frames += until;
        }
    }
    frames + clock.frames_to(to).max(0) as usize
}

/// One pass: a new engine plays the range, and what rings on after it, into memory. Gives
/// the sound (left and right samples in turn) and how many frames of it are the range.
/// `progress` is told how far the pass has got, from 0 to 1, and stops it by answering false.
pub fn pass(
    doc: &Document,
    modules: &[&'static ModuleTable],
    samples: &dyn Fn(&str) -> Option<Arc<Sample>>,
    settings: &Settings,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<(Vec<f32>, usize), Error> {
    let rate = settings.rate as f64;
    // The song is played once through, whatever its loop is set to.
    let mut doc = doc.clone();
    doc.loop_region = None;
    let (mut controller, mut engine, ..) = noot_engine::start(rate, modules.to_vec());
    controller.update(&doc, samples).map_err(Error::Failed)?;
    noot_engine::offline::render(&mut engine, WARM_UP, BLOCK);
    controller.play_song(settings.range.0);

    let body = frames_between(&doc, settings.range, rate);
    let tail = settings.tail.map_or(0, |tail| (tail.seconds * rate) as usize);
    // Where a module is late, everything reaches the output late by as much. That much is
    // left off the start, so that the file starts where the range starts. The notes are
    // still let go where the range ends, which is that much before the end of its sound.
    let late = controller.made_up().min(body);
    noot_engine::offline::render(&mut engine, late, BLOCK);
    let mut sound = vec![0.0; (body + tail) * 2];
    let mut done = 0;
    for part in [body - late, late + tail] {
        for block in sound[done * 2..(done + part) * 2].chunks_mut(BLOCK * 2) {
            engine.process(block);
            done += block.len() / 2;
            if !progress(done as f32 / (body + tail) as f32) {
                return Err(Error::Stopped);
            }
        }
        // The end of the range: the notes are let go, and what follows is their dying away.
        controller.stop();
    }
    Ok((sound, body))
}

/// The finishing steps, always in this order: tails and fade-out, trim silence, normalise.
/// Dither comes last of all, as the file is written. `body` is how many frames are the
/// range that was asked for: the rest is the tail.
pub fn finish(sound: &mut Vec<f32>, body: usize, settings: &Settings) {
    shape(sound, body, settings);
    if settings.trim && !settings.seamless {
        cut(sound, last_sound(sound), settings.rate);
    }
    let peak = peak(sound);
    if settings.normalise && peak > 0.0 {
        sound.iter_mut().for_each(|sample| *sample /= peak);
    }
}

/// The first of the steps: what becomes of the tail.
fn shape(sound: &mut Vec<f32>, body: usize, settings: &Settings) {
    if settings.seamless {
        let (start, tail) = sound.split_at_mut(body * 2);
        for (i, sample) in tail.iter().enumerate().filter(|_| body > 0) {
            start[i % (body * 2)] += sample;
        }
        sound.truncate(body * 2);
    } else if settings.tail.is_some_and(|tail| tail.fade) {
        let tail = &mut sound[body * 2..];
        let frames = (tail.len() / 2) as f32;
        for (i, frame) in tail.chunks_mut(2).enumerate() {
            let gain = 0.5 + 0.5 * (PI * i as f32 / frames).cos();
            frame.iter_mut().for_each(|sample| *sample *= gain);
        }
    }
}

/// The frame after the last one that is not silent.
fn last_sound(sound: &[f32]) -> usize {
    let last = sound.chunks(2).rposition(|frame| frame.iter().any(|sample| sample.abs() > SILENCE));
    last.map_or(0, |last| last + 1)
}

/// Ends the sound after its last frame, with a very short fade so that the cut never clicks.
fn cut(sound: &mut Vec<f32>, last: usize, rate: u32) {
    let fade = rate as usize * END_FADE_MS / 1000;
    let keep = if last > 0 { (last + fade).min(sound.len() / 2) } else { 0 };
    sound.truncate(keep * 2);
    for (i, frame) in sound.chunks_mut(2).rev().take(fade).enumerate() {
        frame.iter_mut().for_each(|sample| *sample *= i as f32 / fade as f32);
    }
}

fn peak(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |peak, sample| peak.max(sample.abs()))
}

/// The samples as whole numbers of this many bits. Dither is two random numbers added
/// together, which spreads the rounding over one step either way with most of it near none.
fn whole_numbers(sound: &[f32], bits: u32, dither: bool) -> Vec<i32> {
    let top = (1i64 << (bits - 1)) as f64;
    // The same noise every time, so that a render can be repeated exactly.
    let mut seed = 0x2545_f491u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f64 / (1 << 24) as f64
    };
    let number = |sample: &f32| {
        let noise = if dither { random() + random() - 1.0 } else { 0.0 };
        (*sample as f64 * (top - 1.0) + noise).round().clamp(-top, top - 1.0) as i32
    };
    sound.iter().map(number).collect()
}

/// Writes finished sound to a file in the format, depth and rate of the settings.
pub fn write(path: &Path, sound: &[f32], settings: &Settings) -> Result<(), Error> {
    let failed = |e: &dyn std::fmt::Display| Error::Failed(format!("{}: {e}", path.display()));
    let bits = match settings.depth {
        Depth::Bits16 => 16,
        Depth::Bits24 => 24,
        Depth::Float32 => 32,
    };
    let frames = |channel: usize| sound.iter().skip(channel).step_by(2).copied().collect::<Vec<f32>>();
    match settings.format {
        Format::Flac => {
            use flacenc::component::BitRepr;
            use flacenc::error::Verify;
            // Flac holds whole numbers only, of 24 bits at the most.
            let bits = bits.min(24) as usize;
            let numbers = whole_numbers(sound, bits as u32, settings.dither);
            let config = flacenc::config::Encoder::default().into_verified().map_err(|(_, e)| failed(&e))?;
            let source = flacenc::source::MemSource::from_samples(&numbers, 2, bits, settings.rate as usize);
            let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size);
            let mut bytes = flacenc::bitsink::ByteSink::new();
            stream.map_err(|e| failed(&e))?.write(&mut bytes).map_err(|e| failed(&e))?;
            std::fs::write(path, bytes.as_slice()).map_err(|e| failed(&e))
        }
        Format::Ogg => {
            let file = std::io::BufWriter::new(std::fs::File::create(path).map_err(|e| failed(&e))?);
            let (rate, two) = (std::num::NonZeroU32::new(settings.rate).unwrap(), std::num::NonZeroU8::new(2).unwrap());
            // The same stream number every time, so that a render can be repeated exactly.
            let mut ogg =
                vorbis_rs::VorbisEncoderBuilder::new_with_serial(rate, two, file, 1).build().map_err(|e| failed(&e))?;
            let (left, right) = (frames(0), frames(1));
            for (left, right) in left.chunks(BLOCK).zip(right.chunks(BLOCK)) {
                ogg.encode_audio_block([left, right]).map_err(|e| failed(&e))?;
            }
            ogg.finish().map(drop).map_err(|e| failed(&e))
        }
        Format::Wav => std::fs::write(path, wav(sound, settings)).map_err(|e| failed(&e)),
    }
}

/// Finished sound as the bytes of a wav file, in the depth and rate of the settings.
pub fn wav(sound: &[f32], settings: &Settings) -> Vec<u8> {
    let (bits, sample_format) = match settings.depth {
        Depth::Bits16 => (16, hound::SampleFormat::Int),
        Depth::Bits24 => (24, hound::SampleFormat::Int),
        Depth::Float32 => (32, hound::SampleFormat::Float),
    };
    let spec = hound::WavSpec { channels: 2, sample_rate: settings.rate, bits_per_sample: bits, sample_format };
    let mut bytes = std::io::Cursor::new(Vec::new());
    let mut wav = hound::WavWriter::new(&mut bytes, spec).expect("memory can always be written to");
    if settings.depth == Depth::Float32 {
        sound.iter().for_each(|sample| wav.write_sample(*sample).unwrap());
    } else {
        whole_numbers(sound, bits as u32, settings.dither).into_iter().for_each(|n| wav.write_sample(n).unwrap());
    }
    wav.finalize().unwrap();
    bytes.into_inner()
}

/// Renders a stretch of the song to a file: one pass, the finishing steps, and the writing.
pub fn render(
    doc: &Document,
    modules: &[&'static ModuleTable],
    samples: &dyn Fn(&str) -> Option<Arc<Sample>>,
    settings: &Settings,
    path: &Path,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<Rendered, Error> {
    let (mut sound, body) = pass(doc, modules, samples, settings, progress)?;
    finish(&mut sound, body, settings);
    write(path, &sound, settings)?;
    Ok(Rendered { frames: sound.len() / 2, peak: peak(&sound) })
}
