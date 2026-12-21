//! Running the engine without a sound card, for rendering and for tests.
//! Nothing here is real-time code.
#![allow(clippy::disallowed_macros)]

use crate::Engine;
use std::path::Path;

/// `frames` of sound (left and right samples in turn), asked for `block` frames at a time.
pub fn render(engine: &mut Engine, frames: usize, block: usize) -> Vec<f32> {
    // No sound card is waiting, so a long file is read as it is needed, and none of it is
    // missing from the sound. The engine goes on like this when it is run directly afterwards,
    // which is how a render plays the song.
    engine.waits = true;
    let mut out = vec![0.0; frames * 2];
    for block in out.chunks_mut(block * 2) {
        engine.process(block);
    }
    out
}

/// Compares sound with a stored reference file of little-endian f32 samples.
/// The file is written if it is missing, or if NOOT_WRITE_REFERENCE is set.
pub fn check_reference(path: &Path, sound: &[f32], tolerance: f32) -> Result<(), String> {
    if std::env::var_os("NOOT_WRITE_REFERENCE").is_some() || !path.exists() {
        let bytes: Vec<u8> = sound.iter().flat_map(|s| s.to_le_bytes()).collect();
        return std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let reference: Vec<f32> = bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
    if reference.len() != sound.len() {
        return Err(format!("{} samples, the reference has {}", sound.len(), reference.len()));
    }
    match sound.iter().zip(&reference).position(|(a, b)| (a - b).abs() > tolerance) {
        Some(i) => Err(format!("sample {i} is {}, the reference has {}", sound[i], reference[i])),
        None => Ok(()),
    }
}
