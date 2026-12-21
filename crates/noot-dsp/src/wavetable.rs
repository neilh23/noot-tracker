//! Tables of wave shapes for a wavetable synth. A shape is one turn of a wave, and a table is
//! a row of shapes. A table is kept as several copies, each with half the overtones of the
//! one before, so that a high note can be read from a copy that has no overtone too high to
//! be played.
//!
//! Making a table allocates and takes time: it is for setting up, never for playing. Reading
//! one (`level`, `read`) is for playing.

use std::f64::consts::{PI, TAU};

/// How many frames one shape has.
pub const SHAPE: usize = 2048;
/// How many copies of a table there are.
pub const LEVELS: usize = 10;
/// The most shapes a table has.
pub const SHAPES: usize = 256;
/// The overtones that the first copy of a table keeps. Each copy after it keeps half as many.
const MOST: usize = 512;
/// A note is read from the copy whose highest overtone is no higher than this, as a share
/// of the sample rate. It is a little above half: what folds back from there is too high to
/// be heard, and a copy with more overtones is brighter.
const ROOM: f32 = 0.6;

/// The names of the tables that come with the program, in the order of `built_in`.
pub const NAMES: [&str; 6] = ["basic shapes", "pulse width", "overtones", "formants", "soft to bright", "metal"];

/// The spectrum of a sound whose length is a power of two, in place of it.
pub(crate) fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        for k in 0..len / 2 {
            let (sin, cos) = (-TAU * k as f64 / len as f64).sin_cos();
            for start in (0..n).step_by(len) {
                let (a, b) = (start + k, start + k + len / 2);
                let t = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                (re[b], im[b]) = (re[a] - t.0, im[a] - t.1);
                (re[a], im[a]) = (re[a] + t.0, im[a] + t.1);
            }
        }
        len *= 2;
    }
}

/// One shape from its overtones. `overtone` gives, for the number of an overtone from 1 up,
/// how much of it there is as a sine and as a cosine. The shape is as loud at its peak as 1.
#[allow(clippy::disallowed_macros, clippy::disallowed_methods)]
fn shape(shapes: &mut Vec<f32>, overtone: impl Fn(usize) -> (f64, f64)) {
    let (mut re, mut im) = (vec![0.0; SHAPE], vec![0.0; SHAPE]);
    for number in 1..SHAPE / 2 {
        let (sine, cosine) = overtone(number);
        // The spectrum the other way up: the same transform then gives the sound back.
        (re[number], im[number]) = (cosine, sine);
        (re[SHAPE - number], im[SHAPE - number]) = (cosine, -sine);
    }
    fft(&mut re, &mut im);
    let peak = re.iter().fold(0f64, |most, x| most.max(x.abs())).max(1e-12);
    shapes.extend(re.iter().map(|x| (x / peak) as f32));
}

/// A pulse that is up for `width` of its turn, with its middle at the start of the turn.
fn pulse(width: f64) -> impl Fn(usize) -> (f64, f64) {
    move |number| (0.0, (PI * number as f64 * width).sin() / number as f64)
}

/// The shapes of one of the tables that come with the program, one after another.
#[allow(clippy::disallowed_methods)]
pub fn built_in(which: usize) -> Vec<f32> {
    let odd = |number: usize| number % 2 == 1;
    // Up for an odd overtone and down for an even one, and the other way round.
    let sign = |up: bool| if up { 1.0 } else { -1.0 };
    let mut shapes = Vec::new();
    match which {
        // A sine, a triangle, a saw, a square and a narrow pulse.
        0 => {
            shape(&mut shapes, |number| ((number == 1) as u8 as f64, 0.0));
            shape(&mut shapes, |number| {
                (if odd(number) { sign(number % 4 == 1) / (number * number) as f64 } else { 0.0 }, 0.0)
            });
            shape(&mut shapes, |number| (sign(odd(number)) / number as f64, 0.0));
            shape(&mut shapes, |number| (if odd(number) { 1.0 / number as f64 } else { 0.0 }, 0.0));
            shape(&mut shapes, pulse(0.125));
        }
        // A pulse from a square down to a thin spike.
        1 => (0..16).for_each(|at| shape(&mut shapes, pulse(0.5 * 0.06f64.powf(at as f64 / 15.0)))),
        // One overtone in each shape, from the first to the sixteenth.
        2 => (1..=16).for_each(|only| shape(&mut shapes, |number| ((number == only) as u8 as f64, 0.0))),
        // A saw with one part of it made louder, as a mouth does: the part moves up.
        3 => {
            for at in 0..16 {
                let middle = 2.0 * 16f64.powf(at as f64 / 15.0);
                let wide = 1.0 + 0.25 * middle;
                let lift = move |number: f64| 1.0 + 6.0 * (-((number - middle) / wide).powi(2)).exp();
                shape(&mut shapes, |number| (lift(number as f64) / number as f64, 0.0));
            }
        }
        // From nearly a sine to brighter than a saw.
        4 => {
            for at in 0..16 {
                let falls = 3.0 - 2.2 * at as f64 / 15.0;
                shape(&mut shapes, |number| ((number as f64).powf(-falls), 0.0));
            }
        }
        // A few overtones that are far apart, as those of a bell are, moving further apart.
        _ => {
            for at in 0..16 {
                let apart = 1.0 + at as f64 / 8.0;
                let rings = [1.0, 2.76, 5.4, 8.93, 13.34, 18.64].map(|ratio: f64| (ratio * apart).round() as usize);
                shape(&mut shapes, |number| {
                    let ring = rings.iter().position(|ring| *ring == number);
                    (ring.map_or(0.0, |ring| 1.0 / (ring + 1) as f64), 0.0)
                });
            }
        }
    }
    shapes
}

/// A table cut out of a sound: one shape for each `SHAPE` frames of it, up to `SHAPES`
/// shapes. What is left over at the end is not used. A sound that is shorter than one shape
/// is taken to be one turn of a wave, and is stretched to be one shape.
#[allow(clippy::disallowed_methods)]
pub fn cut(sound: &[f32]) -> Vec<f32> {
    if sound.is_empty() || sound.len() >= SHAPE {
        return sound[..(sound.len() / SHAPE).min(SHAPES) * SHAPE].to_vec();
    }
    let stretched = |frame: usize| {
        let at = frame as f32 * sound.len() as f32 / SHAPE as f32;
        let (from, to) = (sound[at as usize], sound[(at as usize + 1) % sound.len()]);
        from + (to - from) * at.fract()
    };
    (0..SHAPE).map(stretched).collect()
}

/// The copies of a table for every range of notes. `shapes` is one shape after another,
/// `SHAPE` frames each. What comes back is `LEVELS` copies of the whole table, one after
/// another: the first keeps 512 overtones of each shape, the next 256, and so on down to 1.
/// No copy has anything that does not turn: a shape that sits above or below the middle is
/// moved to it.
#[allow(clippy::disallowed_macros)]
pub fn levels(shapes: &[f32]) -> Box<[f32]> {
    let count = shapes.len() / SHAPE;
    let mut table = vec![0.0; LEVELS * count * SHAPE];
    for (number, shape) in shapes.as_chunks::<SHAPE>().0.iter().enumerate() {
        let mut re: Vec<f64> = shape.iter().map(|x| *x as f64).collect();
        let mut im = vec![0.0; SHAPE];
        fft(&mut re, &mut im);
        for level in 0..LEVELS {
            let kept = MOST >> level;
            let (mut back, mut back_im) = (vec![0.0; SHAPE], vec![0.0; SHAPE]);
            for overtone in 1..=kept {
                for bin in [overtone, SHAPE - overtone] {
                    (back[bin], back_im[bin]) = (re[bin], -im[bin]);
                }
            }
            fft(&mut back, &mut back_im);
            let copy = &mut table[(level * count + number) * SHAPE..][..SHAPE];
            copy.iter_mut().zip(&back).for_each(|(frame, x)| *frame = (x / SHAPE as f64) as f32);
        }
    }
    table.into()
}

/// Which copy of a table a note is read from. `step` is the frequency of the note divided by
/// the sample rate.
pub fn level(step: f32) -> usize {
    let fit = ROOM / step.max(1e-6);
    (0..LEVELS - 1).find(|level| (MOST >> level) as f32 <= fit).unwrap_or(LEVELS - 1)
}

/// The sound of a table at one moment. `table` is what `levels` gave for a table of `shapes`
/// shapes. `position` is where in the row of shapes, from 0 at the first to 1 at the last:
/// between two shapes it is a mix of them. `phase` is where in the turn, from 0 to 1.
pub fn read(table: &[f32], shapes: usize, level: usize, position: f32, phase: f32) -> f32 {
    let at = position.clamp(0.0, 1.0) * (shapes - 1) as f32;
    let (first, between) = (at as usize, at.fract());
    let frame = phase * SHAPE as f32;
    let (from, part) = (frame as usize % SHAPE, frame.fract());
    let to = (from + 1) % SHAPE;
    let of = |shape: usize| {
        let turn = &table[(level * shapes + shape) * SHAPE..][..SHAPE];
        turn[from] + (turn[to] - turn[from]) * part
    };
    let sound = of(first);
    if between == 0.0 { sound } else { sound + (of(first + 1) - sound) * between }
}
