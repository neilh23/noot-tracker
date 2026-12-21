//! A long sound file is played from the disk, in its place in the song. It is never whole
//! in memory: the disk reader reads it ahead of the place that is playing.
//!
//! Most tests here run the engine as a render does, where a file is read as it is needed.
//! The last ones run it as a sound card does, where the audio thread never waits.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_core::TICKS_PER_BEAT;
use noot_doc::{ChangeTo, Id, SampleRef};
use noot_engine::stream::FADE;
use noot_module_api::table;
use noot_modules::LongFile;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

static FILES: AtomicU32 = AtomicU32::new(0);

/// A wav file of 32-bit numbers, in a folder of its own. `sound` gives the sides of each frame.
fn wav<const SIDES: usize>(rate: u32, frames: usize, sound: impl Fn(usize) -> [f32; SIDES]) -> PathBuf {
    let name = format!("noot-long-file-{}-{}", std::process::id(), FILES.fetch_add(1, Relaxed));
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&folder).unwrap();
    let spec = hound::WavSpec {
        channels: SIDES as u16,
        sample_rate: rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut wav = hound::WavWriter::create(folder.join("long.wav"), spec).unwrap();
    (0..frames).flat_map(&sound).for_each(|value| wav.write_sample(value).unwrap());
    wav.finalize().unwrap();
    folder.join("long.wav")
}

/// What frame `n` of the counting file holds: a millionth for each frame, so that the sound
/// says which frame of the file it is.
fn frame(n: usize) -> f32 {
    n as f32 / 1e6
}

/// Ten seconds at the rate of the engine, in which every frame says its own number.
fn counting_file() -> PathBuf {
    wav(RATE as u32, 480_000, |n| [frame(n)])
}

/// A long file player with a file in its slot, heard at full volume, and a block for it in
/// the song: where the block starts and how long it is, in beats. A beat is 24 000 frames.
fn player_of(file: &Path, block: (i64, i64)) -> (Rig, Id, Id) {
    let mut rig = Rig::new();
    rig.trap = false;
    let player = rig.add(table::<LongFile>());
    let slot = SampleRef {
        hash: "long".into(),
        name: "long.wav".into(),
        file: file.to_string_lossy().into(),
        ..Default::default()
    };
    rig.edit(|e| e.change_module(player, |m| m.samples[0] = Some(slot)).unwrap());
    let pattern = rig.pattern(player, 16, 4, &[]);
    let block = rig.block(pattern, block.0, block.1);
    (rig, player, block)
}

/// True if the sound is these frames of the counting file, one after another.
fn is_the_file_from(sound: &[f32], first: usize) -> bool {
    sound.iter().enumerate().all(|(n, heard)| (heard - frame(first + n)).abs() < 1e-7)
}

#[test]
fn a_long_file_starts_with_its_block_and_stops_where_the_block_ends() {
    let (mut rig, ..) = player_of(&counting_file(), (1, 2));
    rig.play_song();
    let sound = rig.run(4 * BEAT);
    assert_eq!(peak(&sound[..BEAT]), 0.0, "nothing before the block");
    assert!(is_the_file_from(&sound[BEAT..3 * BEAT], 0), "the file, frame by frame, from its first");
    // Where the block ends the file does not: it fades out over a few frames, with no click.
    let after = &sound[3 * BEAT..];
    assert!(after[0] > 0.9 * frame(2 * BEAT) && after[FADE / 2] < 0.6 * frame(2 * BEAT) && after[FADE / 2] > 0.0);
    assert!(after[..FADE].windows(2).all(|pair| pair[1] < pair[0]), "quieter with each frame");
    assert_eq!(peak(&after[FADE..]), 0.0);
}

#[test]
fn a_song_started_part_of_the_way_through_a_block_plays_the_file_from_that_place() {
    let (mut rig, ..) = player_of(&counting_file(), (1, 6));
    rig.settle();
    rig.controller.play_song(TICKS_PER_BEAT * 5 / 2);
    let sound = rig.run(BEAT);
    // One and a half beats into the block. It fades in, so that the start is not a click.
    assert_eq!(sound[0], 0.0);
    assert!(sound[FADE / 2] > 0.4 * frame(36_000) && sound[FADE / 2] < 0.6 * frame(36_000));
    assert!(is_the_file_from(&sound[FADE..], 36_000 + FADE));

    // A jump while it plays: the file goes with the song.
    rig.controller.play_song(TICKS_PER_BEAT * 5);
    let sound = rig.run(BEAT);
    assert!(is_the_file_from(&sound[FADE..], 4 * BEAT + FADE));
}

#[test]
fn a_block_that_was_trimmed_starts_part_of_the_way_into_the_file() {
    let (mut rig, _, block) = player_of(&counting_file(), (2, 2));
    // Its start was moved a beat later: the file is where it was, and the first beat of it
    // is not heard.
    rig.edit(|e| e.change_block(block, |b| b.offset = TICKS_PER_BEAT).unwrap());
    rig.play_song();
    let sound = rig.run(4 * BEAT);
    assert_eq!(peak(&sound[..2 * BEAT]), 0.0);
    assert!(is_the_file_from(&sound[2 * BEAT + FADE..4 * BEAT], BEAT + FADE));
}

#[test]
fn a_block_that_starts_before_its_file_is_silent_until_the_file_starts() {
    let (mut rig, _, block) = player_of(&counting_file(), (1, 4));
    rig.edit(|e| e.change_block(block, |b| b.offset = -TICKS_PER_BEAT).unwrap());
    rig.play_song();
    let sound = rig.run(4 * BEAT);
    assert_eq!(peak(&sound[..2 * BEAT]), 0.0);
    assert!(is_the_file_from(&sound[2 * BEAT..], 0));
}

#[test]
fn the_file_keeps_its_own_speed_when_the_tempo_of_the_song_changes() {
    let (mut rig, ..) = player_of(&counting_file(), (0, 16));
    // Twice as fast from the third beat on.
    rig.edit(|e| e.add_change(2 * TICKS_PER_BEAT, ChangeTo::Tempo(240.0)).unwrap());
    rig.play_song();
    assert!(is_the_file_from(&rig.run(4 * BEAT), 0), "through the change of tempo with no break");

    // Started from the fifth beat, the file is as far in as the song takes to get there:
    // two beats of 24 000 frames and two of 12 000.
    rig.controller.play_song(4 * TICKS_PER_BEAT);
    let sound = rig.run(BEAT);
    assert!(is_the_file_from(&sound[FADE..], 72_000 + FADE));
}

#[test]
fn a_loop_of_the_song_takes_the_file_back_with_it() {
    let (mut rig, ..) = player_of(&counting_file(), (0, 16));
    rig.edit(|e| e.set_loop(Some((TICKS_PER_BEAT, 2 * TICKS_PER_BEAT))).unwrap());
    rig.play_song();
    let sound = rig.run(4 * BEAT);
    assert!(is_the_file_from(&sound[..2 * BEAT], 0));
    // Each time round it is back at the second beat of the file. Over the first frames the
    // sound it left fades out and the sound it came to fades in.
    assert!(is_the_file_from(&sound[2 * BEAT + FADE..3 * BEAT], BEAT + FADE));
    assert!(is_the_file_from(&sound[3 * BEAT + FADE..], BEAT + FADE));
    let across = &sound[2 * BEAT..2 * BEAT + FADE];
    assert!(across.iter().all(|x| *x > 0.9 * frame(BEAT) && *x < 1.1 * frame(2 * BEAT)), "no gap and no click");
}

#[test]
fn the_sound_ends_where_the_file_does_if_the_block_is_longer() {
    let short = wav(RATE as u32, BEAT + 100, |n| [frame(n)]);
    let (mut rig, ..) = player_of(&short, (0, 4));
    rig.play_song();
    let sound = rig.run(3 * BEAT);
    assert!(is_the_file_from(&sound[..BEAT + 100], 0));
    assert_eq!(peak(&sound[BEAT + 100..]), 0.0);
}

#[test]
fn a_file_at_another_rate_is_played_at_its_own_pitch() {
    // A tone of 300 Hz at full level, in a file of 32 000 frames a second.
    let tone = |n: usize, rate: f64| (std::f64::consts::TAU * 300.0 * n as f64 / rate).sin() as f32;
    let (mut rig, ..) = player_of(&wav(32_000, 64_000, |n| [tone(n, 32_000.0)]), (0, 8));
    rig.play_song();
    let sound = rig.run(2 * BEAT);
    // It is the same tone at the rate of the engine: what is between two frames of the file
    // is on the curve through them and the frames around them. The first frame of a file
    // has no frame before it, so the curve is less sure there.
    let wrong = sound.iter().enumerate().skip(2).map(|(n, heard)| (heard - tone(n, RATE)).abs());
    assert!(wrong.fold(0.0, f32::max) < 0.0001);
    assert!((sound[1] - tone(1, RATE)).abs() < 0.01);
    // Two seconds of file is two seconds of sound, and then it ends.
    let rest = rig.run(3 * BEAT);
    assert!(peak(&rest[..2 * BEAT - 10]) > 0.9 && peak(&rest[2 * BEAT..]) == 0.0);
}

#[test]
fn a_file_with_two_sides_keeps_them_and_a_file_with_one_is_heard_on_both() {
    let (mut rig, ..) = player_of(&wav(RATE as u32, 48_000, |_| [0.5, -0.25]), (0, 2));
    rig.play_song();
    let both = rig.stereo(100);
    assert_eq!((both[20], both[21]), (0.5, -0.25));

    let (mut rig, ..) = player_of(&wav(RATE as u32, 48_000, |_| [0.5]), (0, 2));
    rig.play_song();
    let both = rig.stereo(100);
    assert_eq!((both[20], both[21]), (0.5, 0.5));
}

#[test]
fn a_file_of_whole_numbers_is_read_at_its_full_level() {
    let folder = wav(RATE as u32, 1, |_| [0.0]).parent().unwrap().to_path_buf();
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE as u32,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut wav = hound::WavWriter::create(folder.join("whole.wav"), spec).unwrap();
    (0..48_000).for_each(|_| wav.write_sample(16_384i16).unwrap());
    wav.finalize().unwrap();
    let (mut rig, ..) = player_of(&folder.join("whole.wav"), (0, 2));
    rig.play_song();
    assert_eq!(rig.run(100)[50], 0.5);
}

#[test]
fn the_file_is_heard_only_while_the_song_plays() {
    let (mut rig, ..) = player_of(&counting_file(), (0, 16));
    // While each module plays its own pattern, the file is not heard.
    rig.play();
    assert_eq!(peak(&rig.run(BEAT)), 0.0);
    rig.controller.play_song(TICKS_PER_BEAT);
    assert!(peak(&rig.run(BEAT)) > 0.0);
    // When the song stops, the file fades out over a few frames.
    rig.controller.stop();
    let after = rig.run(BEAT);
    assert!(after[0] > 0.9 * frame(2 * BEAT) && after[FADE / 2] > 0.0 && peak(&after[FADE..]) == 0.0);
    assert!(after[..FADE].windows(2).all(|pair| pair[1] < pair[0]), "quieter with each frame");
}

#[test]
fn a_file_that_cannot_be_found_is_silent_and_everything_else_plays() {
    let (mut rig, ..) = player_of(&PathBuf::from("/nowhere/at all/long.wav"), (0, 16));
    let sine = rig.add(table::<noot_modules::Sine>());
    let pattern = rig.rows(sine, 4, &[60]);
    rig.block(pattern, 0, 4);
    rig.play_song();
    assert!(peak(&rig.run(BEAT)) > 0.1, "the sine is heard");
}

#[test]
fn another_file_in_the_slot_is_played_from_then_on() {
    let (mut rig, player, _) = player_of(&counting_file(), (0, 16));
    rig.play_song();
    assert!(is_the_file_from(&rig.run(BEAT), 0));
    let other = wav(RATE as u32, 480_000, |_| [0.5]);
    let slot = SampleRef {
        hash: "other".into(),
        name: "other.wav".into(),
        file: other.to_string_lossy().into(),
        ..Default::default()
    };
    rig.edit(|e| e.change_module(player, |m| m.samples[0] = Some(slot)).unwrap());
    rig.settle();
    assert_eq!(rig.run(BEAT)[BEAT / 2], 0.5);
}

// ---- As a sound card runs it: the audio thread never waits for the disk, and never
// allocates. The disk reader is run by hand here, in place of its thread.

#[test]
fn what_the_disk_has_not_read_yet_is_silence_and_the_file_fades_in_when_it_comes() {
    let (mut rig, ..) = player_of(&counting_file(), (0, 16));
    rig.trap = true;
    rig.play_song();
    assert_eq!(peak(&rig.run(1024)), 0.0, "nothing has been read yet, and the sound card is not kept waiting");

    assert!(rig.controller.read_ahead().fill());
    let sound = rig.run(1024);
    // The file has moved on with the song while it was not heard.
    assert_eq!(sound[0], 0.0);
    assert!(sound[FADE / 2] > 0.0 && sound[FADE / 2] < 0.6 * frame(1024 + FADE / 2));
    assert!(is_the_file_from(&sound[FADE..], 1024 + FADE));
}

#[test]
fn a_jump_far_ahead_is_silent_until_the_disk_reader_has_got_there() {
    let (mut rig, ..) = player_of(&counting_file(), (0, 16));
    rig.trap = true;
    rig.play_song();
    let disk = rig.controller.read_ahead();
    disk.fill();
    assert!(is_the_file_from(&rig.run(1024)[FADE..], FADE));

    // Six beats on is 144 000 frames into the file: far past what has been read.
    rig.controller.play_song(6 * TICKS_PER_BEAT);
    let sound = rig.run(1024);
    assert!(sound[0] > 0.0 && peak(&sound[FADE..]) == 0.0, "what was playing fades out, and then nothing");
    while disk.fill() {}
    let sound = rig.run(1024);
    assert!(is_the_file_from(&sound[FADE..], 6 * BEAT + 1024 + FADE));
}

#[test]
fn a_jump_to_just_past_what_has_been_read_is_reached_by_the_disk_reader_too() {
    let (mut rig, ..) = player_of(&counting_file(), (0, 16));
    rig.trap = true;
    rig.play_song();
    let disk = rig.controller.read_ahead();
    // The reader stops when the memory for the file is full: 262 144 frames.
    while disk.fill() {}
    assert!(is_the_file_from(&rig.run(1024)[FADE..], FADE));

    // Eleven and a half beats on is 276 000 frames into the file: a little past that.
    rig.controller.play_song(23 * TICKS_PER_BEAT / 2);
    assert_eq!(peak(&rig.run(1024)[FADE..]), 0.0, "not read yet");
    while disk.fill() {}
    let sound = rig.run(1024);
    assert!(is_the_file_from(&sound[FADE..], 276_000 + 1024 + FADE));
}

#[test]
fn a_short_jump_back_needs_nothing_from_the_disk() {
    let (mut rig, ..) = player_of(&counting_file(), (0, 16));
    rig.trap = true;
    rig.play_song();
    let disk = rig.controller.read_ahead();
    while disk.fill() {}
    rig.run(2 * BEAT);
    // Back to the second beat, which was played a beat ago. Nothing is read for it.
    rig.controller.play_song(TICKS_PER_BEAT);
    let sound = rig.run(BEAT);
    assert!(is_the_file_from(&sound[FADE..], BEAT + FADE));
}

#[test]
fn the_disk_reader_keeps_ahead_of_a_file_that_plays_for_longer_than_is_kept_in_memory() {
    let (mut rig, ..) = player_of(&counting_file(), (0, 32));
    rig.trap = true;
    rig.play_song();
    let disk = rig.controller.read_ahead();
    // Nine seconds, read ahead a little after each tenth of a second, as the thread does.
    for tenth in 0..90 {
        while disk.fill() {}
        let sound = rig.run(4800);
        assert!(is_the_file_from(&sound[FADE..], tenth * 4800 + FADE), "tenth {tenth}");
    }
}

#[test]
fn the_disk_reader_thread_reads_ahead_by_itself_and_ends_when_the_engine_has_gone() {
    let (mut rig, ..) = player_of(&counting_file(), (0, 16));
    rig.trap = true;
    let (disk, (done, ended)) = (rig.controller.read_ahead(), std::sync::mpsc::channel());
    std::thread::spawn(move || {
        disk.run();
        let _ = done.send(());
    });
    rig.play_song();
    // The sound card does not wait for the disk: there is silence until the thread has read
    // the start of the file.
    let mut played = 0;
    while peak(&rig.run(480)) == 0.0 {
        played += 480;
        assert!(played < 480 * 1000, "nothing was read in five seconds");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    played += 480;
    // Given a moment, it is well ahead, and the file plays on from where the song is.
    std::thread::sleep(std::time::Duration::from_millis(200));
    let sound = rig.run(BEAT);
    assert!(is_the_file_from(&sound[FADE..], played + FADE));

    drop(rig);
    ended.recv_timeout(std::time::Duration::from_secs(5)).expect("the thread ends with the engine");
}
