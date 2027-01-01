//! What the example effect does, told as tests. Each test plays the module by itself with
//! `noot_module_api::host::play` and looks at the sound.

use noot_module_api::host::play;
use noot_module_api::table;
use noot_tremolo::{DEPTH, RATE, Tremolo};

const SAMPLE_RATE: usize = 48_000;

/// A second of a steady tone through the tremolo, 4 times a second, at this depth: the loudest
/// sample of each hundredth of a second.
fn loudness(depth: f32) -> Vec<f32> {
    let wave = |i: usize| 0.5 * (i as f32 * 1000.0 * std::f32::consts::TAU / SAMPLE_RATE as f32).sin();
    let tone: Vec<f32> = (0..SAMPLE_RATE).map(wave).collect();
    let mut settings = [0.0; 2];
    (settings[RATE], settings[DEPTH]) = (4.0, depth);
    let (left, right) = play(table::<Tremolo>(), SAMPLE_RATE as f64, &settings, &[], &tone, SAMPLE_RATE);
    assert_eq!(left, right, "both sides go up and down together");
    left.chunks(SAMPLE_RATE / 100).map(|part| part.iter().fold(0.0, |top: f32, x| top.max(x.abs()))).collect()
}

#[test]
fn it_turns_the_sound_down_to_nothing_and_up_again_at_full_depth() {
    let loud = loudness(1.0);
    let (least, most) = loud.iter().fold((1.0f32, 0.0f32), |(least, most), x| (least.min(*x), most.max(*x)));
    assert!(least < 0.05 * most, "from {least} to {most}");
    assert!((most - 0.5).abs() < 0.01, "at the top the sound is as loud as it came in: {most}");
}

#[test]
fn it_goes_down_as_many_times_a_second_as_its_rate() {
    let quiet: Vec<bool> = loudness(1.0).iter().map(|x| *x < 0.1).collect();
    let dips = quiet.windows(2).filter(|pair| !pair[0] && pair[1]).count();
    assert_eq!(dips, 4);
}

#[test]
fn it_leaves_the_sound_alone_at_no_depth() {
    let loud = loudness(0.0);
    assert!(loud.iter().all(|x| (x - 0.5).abs() < 0.01), "{loud:?}");
}
