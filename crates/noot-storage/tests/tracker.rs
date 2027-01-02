//! The song files of other trackers, read for their samples: what is listed of a file of
//! each kind, the sound of a sample, its pitch and its loop, and a path that goes through a
//! tracker file as through a folder. The tests write every file themselves.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::tracker::{Bits, Given, ItSample, it_file, mod_file, s3m_file, xm_file};
use common::zip_file::zip;
use noot_storage::tracker::{Loop, Tracker, folder, is_tracker_file, read_sample, through};
use std::path::{Path, PathBuf};

/// An empty folder for a test.
fn scratch(test: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("noot-tracker-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

/// A short sound whose numbers are all different: a rise, a fall below 0, and a rise.
fn wave(frames: usize) -> Vec<i16> {
    (0..frames).map(|n| (((n * 37) % 200) as i16 - 100) * 256).collect()
}

/// The numbers of a channel of a sound that was read, as 16 bits.
fn numbers(sound: &noot_core::Sample, channel: usize) -> Vec<i16> {
    let frames = sound.frames();
    sound.data[channel * frames..][..frames].iter().map(|value| (value * 32768.0) as i16).collect()
}

fn forward(start: u32, end: u32) -> Option<Loop> {
    Some(Loop { start, end, back_and_forth: false })
}

#[test]
fn a_mod_file_gives_its_samples_with_their_names_their_loops_and_their_fine_tune() {
    let kick = Given { round: Some((8, 24)), ..Given::new("kick", &wave(40)) };
    let file = mod_file("first song", &[kick, Given::new("", &wave(20))], 0x0F);
    let tracker = Tracker::read(&file).unwrap();
    assert_eq!(tracker.title, "first song");
    let names: Vec<String> = tracker.samples.iter().map(|sample| sample.file_name()).collect();
    assert_eq!(names, ["01 kick", "02 (no name)"], "the 29 samples with no sound are not listed");

    let (kick, other) = (&tracker.samples[0], &tracker.samples[1]);
    assert_eq!((kick.frames, kick.channels, kick.bits, kick.round), (40, 1, 8, forward(8, 24)));
    assert_eq!(other.round, None, "a loop of one word is no loop");
    // A fine tune of 15 is one eighth of a semitone down.
    assert!((kick.rate - 8363.0 * 2f64.powf(-1.0 / 96.0)).abs() < 0.01, "{}", kick.rate);
    assert_eq!(other.rate, 8363.0);
    assert_eq!(numbers(&kick.sound(&file).unwrap(), 0), wave(40));
    assert_eq!(numbers(&other.sound(&file).unwrap(), 0), wave(20), "the second sound follows the first");
}

#[test]
fn the_orders_past_the_end_of_a_mod_song_count_only_when_the_file_is_as_long_as_they_say() {
    let mut file = mod_file("", &[Given::new("kick", &wave(40))], 0);
    // An order that is not played names pattern 9, and the file has one pattern.
    file[952 + 100] = 9;
    let tracker = Tracker::read(&file).unwrap();
    assert_eq!(numbers(&tracker.samples[0].sound(&file).unwrap(), 0), wave(40));
}

#[test]
fn an_s3m_file_gives_samples_of_8_and_16_bits_with_one_channel_or_two() {
    let bass = Given { round: Some((4, 30)), rate: 22_050, ..Given::new("bass", &wave(32)) };
    let pad =
        Given { channels: vec![wave(50), wave(50).into_iter().rev().collect()], wide: true, ..Given::new("pad", &[]) };
    let file = s3m_file("second song", &[bass, pad.clone()]);
    let tracker = Tracker::read(&file).unwrap();
    assert_eq!(tracker.title, "second song");
    let (bass, read) = (&tracker.samples[0], &tracker.samples[1]);
    assert_eq!((bass.file_name().as_str(), bass.rate, bass.round), ("01 bass", 22_050.0, forward(4, 30)));
    assert_eq!(numbers(&bass.sound(&file).unwrap(), 0), wave(32), "numbers without a sign are read");
    assert_eq!((read.frames, read.channels, read.bits), (50, 2, 16));
    let sound = read.sound(&file).unwrap();
    assert_eq!((numbers(&sound, 0), numbers(&sound, 1)), (pad.channels[0].clone(), pad.channels[1].clone()));
}

#[test]
fn an_xm_file_gives_the_samples_of_every_instrument_tuned_and_with_loops_that_go_back_and_forth() {
    let strings = Given { round: Some((10, 30)), back_and_forth: true, wide: true, ..Given::new("", &wave(40)) };
    let low = Given { round: Some((0, 16)), ..Given::new("low tom", &wave(16)) };
    let high = Given { channels: vec![wave(24), wave(24)], ..Given::new("high tom", &[]) };
    // The second instrument has no sample. The samples are a semitone and a half up.
    let instruments: [(&str, &[Given]); 3] = [("Strings", &[strings]), ("Empty", &[]), ("Toms", &[low, high])];
    let file = xm_file("third song", &instruments, (64, 1));
    let tracker = Tracker::read(&file).unwrap();
    assert_eq!(tracker.title, "third song");
    let names: Vec<String> = tracker.samples.iter().map(|sample| sample.file_name()).collect();
    assert_eq!(names, ["01 Strings", "02 low tom", "03 high tom"], "a sample with no name has that of its instrument");

    let strings = &tracker.samples[0];
    assert_eq!(strings.round, Some(Loop { start: 10, end: 30, back_and_forth: true }));
    assert!((strings.rate - 8363.0 * 2f64.powf(1.5 / 12.0)).abs() < 0.01, "{}", strings.rate);
    assert_eq!(numbers(&strings.sound(&file).unwrap(), 0), wave(40), "16 bits, each the change from the one before");
    assert_eq!(tracker.samples[1].round, forward(0, 16));
    assert_eq!(numbers(&tracker.samples[1].sound(&file).unwrap(), 0), wave(16));
    let high = tracker.samples[2].sound(&file).unwrap();
    assert_eq!((high.channels, numbers(&high, 0), numbers(&high, 1)), (2, wave(24), wave(24)));
}

#[test]
fn an_it_file_gives_its_samples_and_the_loop_for_while_the_key_is_down_comes_first() {
    let plain = Given { round: Some((5, 25)), back_and_forth: true, rate: 44_100, ..Given::new("lead", &wave(30)) };
    let held = Given { round: Some((0, 40)), wide: true, ..Given::new("choir", &wave(40)) };
    let samples = [
        ItSample { sample: plain, ..ItSample::default() },
        ItSample { sample: held, sustain: Some((10, 20, true)), ..ItSample::default() },
    ];
    for mptm in [false, true] {
        let file = it_file("fourth song", &samples, mptm);
        let tracker = Tracker::read(&file).unwrap();
        assert_eq!(tracker.title, "fourth song");
        let (lead, choir) = (&tracker.samples[0], &tracker.samples[1]);
        assert_eq!((lead.file_name().as_str(), lead.rate), ("01 lead", 44_100.0));
        assert_eq!(lead.round, Some(Loop { start: 5, end: 25, back_and_forth: true }));
        assert_eq!(choir.round, Some(Loop { start: 10, end: 20, back_and_forth: true }), "the sustain loop");
        assert_eq!(numbers(&lead.sound(&file).unwrap(), 0), wave(30));
        assert_eq!(numbers(&choir.sound(&file).unwrap(), 0), wave(40));
    }
}

#[test]
fn a_packed_sample_of_an_it_file_is_unpacked_through_every_change_of_width() {
    // A sample of 8 bits starts at a width of 9 bits. Each number is the change from the
    // number before.
    let mut bits = Bits::default();
    bits.put(100, 9);
    bits.put(-3 & 0xFF, 9);
    // At 9 bits, a value with its top bit set names the new width: 5 bits.
    bits.put(0x100 | 4, 9);
    bits.put(7, 5);
    bits.put(-15, 5);
    // Under 7 bits, the lowest number of the width says that a new width follows in 3 bits.
    // The width that is in use is never named, so 6 stands for 8 bits.
    bits.put(-16, 5);
    bits.put(6, 3);
    bits.put(-120, 8);
    // From 7 bits up, 8 values in the middle name the new width. The eighth is 9 bits.
    bits.put(123 + 8, 8);
    bits.put(50, 9);
    let changes = [100, -3, 7, -15, -120, 50];
    let sound: Vec<i16> = changes
        .iter()
        .scan(0i8, |sum, change| {
            *sum = sum.wrapping_add(*change as i8);
            Some((*sum as i16) << 8)
        })
        .collect();
    let sample = Given::new("packed", &sound);
    let packed = ItSample { sample, packed: Some(bits.block()), ..ItSample::default() };
    let file = it_file("", &[packed], false);
    let tracker = Tracker::read(&file).unwrap();
    assert_eq!(numbers(&tracker.samples[0].sound(&file).unwrap(), 0), sound);
}

#[test]
fn a_packed_sample_of_16_bits_in_two_channels_has_a_block_for_each_and_can_be_changes_of_changes() {
    // 17 bits for each number, and no change of width.
    let block = |changes: &[i32]| {
        let mut bits = Bits::default();
        changes.iter().for_each(|change| bits.put(*change & 0xFFFF, 17));
        bits.block()
    };
    let (left, right) = ([1000, -250, 30, 4], [-7, 7, 700, -70]);
    // As Impulse Tracker 2.15 packs, each number is the sum of the sums of the changes.
    let twice = |changes: &[i32]| {
        let sums: Vec<i32> = changes
            .iter()
            .scan(0, |sum, change| {
                *sum += change;
                Some(*sum)
            })
            .collect();
        sums.iter()
            .scan(0, |sum, change| {
                *sum += change;
                Some(*sum as i16)
            })
            .collect::<Vec<i16>>()
    };
    let sample = Given { channels: vec![twice(&left), twice(&right)], wide: true, ..Given::new("wide", &[]) };
    let packed = Some([block(&left), block(&right)].concat());
    let file = it_file("", &[ItSample { sample: sample.clone(), packed, double: true, ..ItSample::default() }], false);
    let tracker = Tracker::read(&file).unwrap();
    let sound = tracker.samples[0].sound(&file).unwrap();
    assert_eq!((sound.channels, sound.bits), (2, 16));
    assert_eq!((numbers(&sound, 0), numbers(&sound, 1)), (sample.channels[0].clone(), sample.channels[1].clone()));
}

#[test]
fn a_file_that_was_cut_short_gives_what_is_left_of_it_and_a_file_of_another_kind_is_refused() {
    let looped = Given { round: Some((20, 40)), ..Given::new("kick", &wave(48)) };
    let mut file = s3m_file("", &[looped, Given::new("snare", &wave(48))]);
    // The last 18 bytes are gone: the second sound has 30 left, and the first is whole.
    file.truncate(file.len() - 18);
    let tracker = Tracker::read(&file).unwrap();
    assert_eq!((tracker.samples[0].frames, tracker.samples[0].round), (48, forward(20, 40)));
    assert_eq!(tracker.samples[1].frames, 30);
    assert_eq!(numbers(&tracker.samples[1].sound(&file).unwrap(), 0), wave(48)[..30]);
    // With 48 more bytes gone, the first sound has 30 left, and its loop does not fit it.
    file.truncate(file.len() - 48);
    let tracker = Tracker::read(&file).unwrap();
    assert_eq!((tracker.samples.len(), tracker.samples[0].frames, tracker.samples[0].round), (1, 30, None));

    assert_eq!(Tracker::read(b"RIFF a wav file").unwrap_err(), "is not a tracker file that is read");
    assert_eq!(Tracker::read(&[]).unwrap_err(), "is not a tracker file that is read");
}

#[test]
fn a_path_goes_through_a_tracker_file_as_through_a_folder_on_the_disk_and_in_a_zip_file() {
    let folder_of_test = scratch("path");
    let kick = Given { round: Some((8, 24)), ..Given::new("kick", &wave(40)) };
    let song = mod_file("song", &[kick, Given::new("snare", &wave(20))], 0);
    let on_disk = folder_of_test.join("song.mod");
    std::fs::write(&on_disk, &song).unwrap();
    let pack = folder_of_test.join("pack.zip");
    std::fs::write(&pack, zip(&[(b"Songs/song.mod".to_vec(), song)])).unwrap();

    assert!(is_tracker_file(Path::new("a/Tune.XM")) && !is_tracker_file(Path::new("a/tune.wav")));
    for file in [on_disk, pack.join("Songs/song.mod")] {
        assert_eq!(folder(&file).unwrap(), ["01 kick", "02 snare"]);
        assert_eq!(through(&file.join("02 snare")), Some((file.clone(), "02 snare".to_string())));
        let (sound, round) = read_sample(&file, "01 kick").unwrap();
        assert_eq!((numbers(&sound, 0), round), (wave(40), forward(8, 24)));
        assert_eq!(read_sample(&file, "09 gone").unwrap_err(), "song.mod has no sample 09 gone");
    }
    // A file that is not there, and a file that is no tracker file, lead nowhere.
    assert_eq!(through(&folder_of_test.join("gone.mod/01 kick")), None);
    assert_eq!(through(&pack.join("Songs/song.mod")), None, "the tracker file itself is no sample");
    std::fs::write(folder_of_test.join("text.mod"), "words").unwrap();
    assert_eq!(folder(&folder_of_test.join("text.mod")).unwrap_err(), "text.mod is not a tracker file that is read");
}
