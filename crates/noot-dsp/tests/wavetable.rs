//! Tables of wave shapes: the tables that come with the program, a table cut out of a sound,
//! the copies of a table for high notes, and how a table is read.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use noot_dsp::wavetable::{LEVELS, NAMES, SHAPE, SHAPES, built_in, cut, level, levels, read};
use std::f32::consts::TAU;

/// How much of an overtone there is in one turn of a wave.
fn overtone(turn: &[f32], number: usize) -> f32 {
    let angle = |frame: usize| TAU * (number * frame) as f32 / turn.len() as f32;
    let sin: f32 = turn.iter().enumerate().map(|(frame, x)| x * angle(frame).sin()).sum();
    let cos: f32 = turn.iter().enumerate().map(|(frame, x)| x * angle(frame).cos()).sum();
    2.0 * (sin * sin + cos * cos).sqrt() / turn.len() as f32
}

/// One turn of a saw wave that has every overtone a shape can hold.
fn saw() -> Vec<f32> {
    (0..SHAPE).map(|frame| 2.0 * frame as f32 / SHAPE as f32 - 1.0).collect()
}

/// A copy of a table of one shape.
fn copy(table: &[f32], level: usize) -> &[f32] {
    &table[level * SHAPE..][..SHAPE]
}

#[test]
fn each_copy_of_a_table_keeps_half_the_overtones_of_the_one_before() {
    let table = levels(&saw());
    assert_eq!(table.len(), LEVELS * SHAPE);
    // The overtones of a saw: the first is 2 / pi, and each one after is that over its number.
    let of_a_saw = |number: usize| 2.0 / (std::f32::consts::PI * number as f32);
    for (level, kept) in [512, 256, 128, 64, 32, 16, 8, 4, 2, 1].into_iter().enumerate() {
        let turn = copy(&table, level);
        assert!((overtone(turn, 1) - of_a_saw(1)).abs() < 0.001, "copy {level} has the first overtone");
        assert!((overtone(turn, kept) - of_a_saw(kept)).abs() < 0.001, "copy {level} has overtone {kept}");
        assert!(overtone(turn, kept + 1) < 1e-5, "and nothing above it: {}", overtone(turn, kept + 1));
    }
    // The last copy is a sine wave.
    let sine = copy(&table, LEVELS - 1);
    let peak = sine.iter().fold(0f32, |most, x| most.max(x.abs()));
    assert!((peak - of_a_saw(1)).abs() < 0.001);
}

#[test]
fn a_shape_that_sits_above_the_middle_is_moved_to_it() {
    let lifted: Vec<f32> = saw().iter().map(|x| x + 0.5).collect();
    let table = levels(&lifted);
    let mean = copy(&table, 0).iter().sum::<f32>() / SHAPE as f32;
    assert!(mean.abs() < 1e-5, "{mean}");
}

#[test]
fn a_higher_note_is_read_from_a_copy_with_fewer_overtones() {
    // At 48 000 frames a second. The highest overtone of the copy is never above 28 800 Hz.
    let for_hz = |hz: f32| level(hz / 48_000.0);
    assert_eq!(for_hz(27.5), 0, "all 512 overtones of a very low note fit");
    assert_eq!(for_hz(110.0), 1, "256 overtones of 110 Hz reach 28 160 Hz");
    assert_eq!(for_hz(440.0), 3, "64 overtones of 440 Hz reach 28 160 Hz");
    assert_eq!(for_hz(1760.0), 5, "16 overtones of 1760 Hz reach 28 160 Hz");
    assert_eq!(for_hz(15_000.0), 9, "the highest notes are a sine wave");
    for hz in [20.0, 55.0, 123.0, 1000.0, 4321.0, 20_000.0] {
        let kept = 512 >> for_hz(hz);
        assert!(kept as f32 * hz <= 28_800.0 || kept == 1, "{hz} Hz: {kept} overtones");
    }
}

#[test]
fn a_table_is_read_between_its_frames_and_between_its_shapes() {
    // Two shapes: a sine wave, and the same an octave up.
    let wave = |turns: usize| (0..SHAPE).map(move |frame| (TAU * (turns * frame) as f32 / SHAPE as f32).sin());
    let shapes: Vec<f32> = wave(1).chain(wave(2)).collect();
    let table = levels(&shapes);
    let at = |position: f32, phase: f32| read(&table, 2, 0, position, phase);
    // A quarter of the way round, the first is at its top and the second is back at nothing.
    assert!((at(0.0, 0.25) - 1.0).abs() < 1e-4 && at(1.0, 0.25).abs() < 1e-4);
    assert!((at(1.0, 0.125) - 1.0).abs() < 1e-4);
    assert!((at(0.5, 0.25) - 0.5).abs() < 1e-4, "half way between the two shapes is half of each");
    assert!((at(0.25, 0.125) - (0.75 * 0.125f32.mul_add(TAU, 0.0).sin() + 0.25)).abs() < 1e-4);
    // Between two frames it is on the line from one to the next.
    let (one, next) = (at(0.0, 100.0 / SHAPE as f32), at(0.0, 101.0 / SHAPE as f32));
    assert!((at(0.0, 100.5 / SHAPE as f32) - 0.5 * (one + next)).abs() < 1e-6);
    // The end of the turn runs on into its start.
    assert!(at(0.0, 0.99999).abs() < 1e-3);
}

#[test]
fn a_table_is_cut_out_of_a_sound_in_pieces_of_2048_frames() {
    let sound: Vec<f32> = (0..3 * SHAPE + 100).map(|frame| frame as f32).collect();
    let table = cut(&sound);
    assert_eq!(table.len(), 3 * SHAPE, "three whole shapes: the 100 frames left over are not used");
    assert_eq!(table[SHAPE], SHAPE as f32, "the second shape starts where the first ends");
    assert_eq!(cut(&vec![0.0; 300 * SHAPE]).len(), SHAPES * SHAPE, "no more than 256 shapes");
    assert!(cut(&[]).is_empty());
}

#[test]
fn a_sound_shorter_than_one_shape_is_one_turn_of_a_wave_stretched_to_a_shape() {
    // One turn of a sine wave in 600 frames, as many files of single waves have it.
    let short: Vec<f32> = (0..600).map(|frame| (TAU * frame as f32 / 600.0).sin()).collect();
    let table = cut(&short);
    assert_eq!(table.len(), SHAPE);
    assert!((overtone(&table, 1) - 1.0).abs() < 0.001, "{}", overtone(&table, 1));
    assert!(overtone(&table, 2) < 0.001);
}

#[test]
fn the_tables_that_come_with_the_program_are_whole_shapes_as_loud_as_each_other() {
    for (which, name) in NAMES.into_iter().enumerate() {
        let shapes = built_in(which);
        assert!(shapes.len() >= 5 * SHAPE && shapes.len().is_multiple_of(SHAPE), "{name}");
        for (number, shape) in shapes.chunks(SHAPE).enumerate() {
            let peak = shape.iter().fold(0f32, |most, x| most.max(x.abs()));
            assert!((peak - 1.0).abs() < 1e-4, "{name}, shape {number}: {peak}");
            let mean = shape.iter().sum::<f32>() / SHAPE as f32;
            assert!(mean.abs() < 1e-4, "{name}, shape {number} is about the middle: {mean}");
        }
    }
}

#[test]
fn the_basic_shapes_are_a_sine_a_triangle_a_saw_a_square_and_a_narrow_pulse() {
    let shapes = built_in(0);
    let [sine, triangle, saw, square, pulse] = [0, 1, 2, 3, 4].map(|shape| &shapes[shape * SHAPE..][..SHAPE]);
    assert!((overtone(sine, 1) - 1.0).abs() < 1e-4 && overtone(sine, 2) < 1e-4);
    // A triangle and a square have only the odd overtones. Those of a triangle fall away faster.
    for odd_only in [triangle, square] {
        assert!(overtone(odd_only, 2) < 1e-4 && overtone(odd_only, 3) > 0.05);
    }
    assert!((overtone(triangle, 3) / overtone(triangle, 1) - 1.0 / 9.0).abs() < 0.001);
    assert!((overtone(square, 3) / overtone(square, 1) - 1.0 / 3.0).abs() < 0.001);
    assert!((overtone(saw, 2) / overtone(saw, 1) - 0.5).abs() < 0.001);
    // A pulse that is up for an eighth of its turn has no eighth overtone.
    assert!(overtone(pulse, 8) < 1e-4 && overtone(pulse, 7) > 0.03);
}

#[test]
fn the_overtones_table_has_one_overtone_in_each_shape() {
    let shapes = built_in(NAMES.iter().position(|name| *name == "overtones").unwrap());
    assert_eq!(shapes.len(), 16 * SHAPE);
    for (number, shape) in shapes.chunks(SHAPE).enumerate() {
        assert!((overtone(shape, number + 1) - 1.0).abs() < 1e-4, "shape {number}");
        assert!(overtone(shape, number + 2) < 1e-4 && overtone(shape, number.max(1)) < 1e-4 || number == 0);
    }
}

#[test]
fn a_high_note_read_from_its_copy_has_no_false_tones() {
    // A saw at 5000 Hz: its copy keeps 4 overtones, up to 20 000 Hz. Read from the first
    // copy instead, its higher overtones fold back and are heard where no overtone is.
    let table = levels(&built_in(0)[2 * SHAPE..3 * SHAPE]);
    let step = 5000.0 / 48_000.0;
    let play = |level: usize| -> Vec<f32> {
        (0..48_000).map(|frame| read(&table, 1, level, 0.0, (frame as f32 * step).fract())).collect()
    };
    let at = |sound: &[f32], hz: usize| overtone(sound, hz);
    let (right, wrong) = (play(level(step)), play(0));
    assert_eq!(level(step), 7);
    // The sixth overtone, at 30 000 Hz, would fold back to 18 000 Hz, and the tenth to 2000 Hz.
    assert!(at(&right, 5000) > 0.3 && at(&right, 18_000) < 0.002 && at(&right, 2000) < 0.002);
    assert!(at(&wrong, 18_000) > 0.05 && at(&wrong, 2000) > 0.03, "{} {}", at(&wrong, 18_000), at(&wrong, 2000));
}
