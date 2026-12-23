//! Packs the sound of the first piano for the program: `noot.wav` at the top of the project
//! becomes one side at four bits a frame, an eighth of its size.

// A build script is not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

#[path = "src/piano/v1/adpcm.rs"]
mod adpcm;

use std::path::Path;
use std::{env, fs};

fn main() {
    let wav = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../noot.wav");
    println!("cargo:rerun-if-changed={}", wav.display());
    let wav = fs::read(&wav).expect("noot.wav is at the top of the project");
    let number = |at: usize, bytes: usize| (0..bytes).fold(0u32, |n, i| n | (wav[at + i] as u32) << (8 * i));

    // After its first twelve bytes the file is chunks: a name, a length, and that many bytes.
    let (mut at, mut format, mut sound) = (12, None, None);
    while at + 8 <= wav.len() {
        let length = number(at + 4, 4) as usize;
        match &wav[at..at + 4] {
            b"fmt " => format = Some(at + 8),
            b"data" => sound = Some((at + 8, length)),
            _ => {}
        }
        at += 8 + length + length % 2;
    }
    let (format, (from, length)) = (format.expect("a fmt chunk"), sound.expect("a data chunk"));
    let (kind, sides, rate, bits) =
        (number(format, 2), number(format + 2, 2) as usize, number(format + 4, 4), number(format + 14, 2));
    assert!(kind == 1 && bits == 16, "noot.wav must hold whole numbers of 16 bits");

    // What is written: frames a second, how many frames, and then the frames, two to a byte.
    let frames = length / (2 * sides);
    let mut packed = Vec::new();
    packed.extend(rate.to_le_bytes());
    packed.extend((frames as u32).to_le_bytes());
    let mut state = adpcm::State::default();
    for frame in 0..frames {
        // The sides are put together.
        let side = |side: usize| number(from + 2 * (frame * sides + side), 2) as u16 as i16 as i32;
        let bits = bits_for(&state, (0..sides).map(side).sum::<i32>() / sides as i32);
        state.next(bits);
        match frame % 2 {
            0 => packed.push(bits),
            _ => *packed.last_mut().unwrap() |= bits << 4,
        }
    }
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("noot.adpcm"), packed).unwrap();
}

/// The four bits that bring the sound nearest to where it is wanted.
fn bits_for(state: &adpcm::State, wanted: i32) -> u8 {
    let step = adpcm::STEPS[state.step];
    let mut left = (wanted - state.at).abs();
    let mut bits = if wanted < state.at { 8 } else { 0 };
    for (bit, size) in [(4, step), (2, step >> 1), (1, step >> 2)] {
        if left >= size {
            bits |= bit;
            left -= size;
        }
    }
    bits
}
