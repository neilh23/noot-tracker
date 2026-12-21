//! The long file player: a file that is played from the disk, in its place in the song.
//! The project keeps where the file is, and not its sound.

mod common;

use common::{BEAT, Studio};
use noot_app::{Action, Selected};
use noot_core::TICKS_PER_BEAT;
use noot_doc::{ChangeTo, Id};
use std::path::PathBuf;

/// How many frames the sound of a long file takes to fade in where it does not start at
/// its first frame.
const FADE: usize = 256;

/// What frame `n` of the counting file holds: a millionth for each frame, so that the sound
/// says which frame of the file it is.
fn frame(n: usize) -> f32 {
    n as f32 / 1e6
}

/// True if the sound is these frames of the counting file, one after another.
fn is_the_file_from(sound: &[f32], first: usize) -> bool {
    sound.iter().enumerate().all(|(n, heard)| (heard - frame(first + n)).abs() < 1e-7)
}

/// Writes the counting file, of so many seconds, into the folder of the session.
fn counting_file(studio: &Studio, seconds: usize) -> PathBuf {
    let path = studio.folder.join("long.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut wav = hound::WavWriter::create(&path, spec).unwrap();
    (0..seconds * 48_000).for_each(|n| wav.write_sample(frame(n)).unwrap());
    wav.finalize().unwrap();
    path
}

/// A long file player, wired to the output, with the counting file in its slot.
fn with_a_long_file(seconds: usize) -> (Studio, Id) {
    let mut studio = Studio::new();
    let player = studio.add_wired("noot.file");
    let path = counting_file(&studio, seconds);
    studio.run(Action::LoadSample { module: player, slot: 0, path });
    studio.app.wait();
    (studio, player)
}

/// Plays the song from a place, in beats, and gives the sound of the next beats.
fn song_from(studio: &mut Studio, beat: i64, beats: usize) -> Vec<f32> {
    studio.settle();
    studio.run(Action::SetSongMode(true));
    studio.run(Action::SetSongCursor(beat * TICKS_PER_BEAT));
    studio.run(Action::PlayFromCursor);
    let sound = studio.sound(beats * BEAT);
    studio.run(Action::Stop);
    sound
}

fn the_block(studio: &Studio) -> noot_doc::Block {
    let blocks: Vec<_> = studio.app.doc().lanes.iter().flat_map(|lane| lane.blocks.iter()).collect();
    assert_eq!(blocks.len(), 1);
    *blocks[0]
}

#[test]
fn a_long_file_goes_into_its_player_by_its_path_and_its_sound_stays_on_the_disk() {
    let (studio, player) = with_a_long_file(2);
    let slot = studio.app.doc().module(player).unwrap().samples[0].clone().unwrap();
    assert_eq!((slot.name.as_str(), PathBuf::from(&slot.file)), ("long.wav", studio.folder.join("long.wav")));
    assert!(studio.app.sample(player, 0).is_none(), "the sound is not in memory");
    assert_eq!(studio.app.undo_label(), Some("Load long.wav into Long file player"));
    // What the program knows of it: how long it is, and the lows and highs of its wave.
    let file = studio.app.long_file(player).unwrap();
    assert_eq!((file.frames, file.rate, file.channels, file.seconds()), (96_000, 48_000.0, 1, 2.0));
    let (low, high) = file.range(0.5..1.0);
    assert!((frame(22_000)..=frame(24_000)).contains(&low) && (frame(48_000)..=frame(50_000)).contains(&high));
    assert_eq!((file.range(-1.0..0.0), file.range(2.5..3.0)), ((0.0, 0.0), (0.0, 0.0)), "nothing outside the file");
}

#[test]
fn a_file_that_is_not_a_wav_file_is_not_loaded() {
    let mut studio = Studio::new();
    let player = studio.add_wired("noot.file");
    let path = studio.folder.join("notes.txt");
    std::fs::write(&path, "not a sound").unwrap();
    studio.run(Action::LoadSample { module: player, slot: 0, path });
    studio.app.wait();
    assert!(studio.app.doc().module(player).unwrap().samples[0].is_none());
    assert!(studio.app.status.starts_with("notes.txt was not loaded: not a wav file"), "{}", studio.app.status);
}

#[test]
fn a_block_for_a_long_file_is_as_long_as_the_file() {
    // Two seconds, at 120 beats a minute, is four beats.
    let (mut studio, player) = with_a_long_file(2);
    studio.run(Action::AddBlockOn { module: player, start: TICKS_PER_BEAT });
    let block = the_block(&studio);
    assert_eq!((block.start, block.length), (TICKS_PER_BEAT, 4 * TICKS_PER_BEAT));
    assert_eq!(studio.app.view.selected, Selected::Block(block.id));

    // Where the song gets twice as fast a beat after the block starts, the file lasts for
    // one beat at the old tempo and six at the new one.
    studio.run(Action::Undo);
    studio.run(Action::AddChange { tick: 2 * TICKS_PER_BEAT, to: ChangeTo::Tempo(240.0) });
    studio.run(Action::AddBlockOn { module: player, start: TICKS_PER_BEAT });
    assert_eq!(the_block(&studio).length, 7 * TICKS_PER_BEAT);
}

#[test]
fn the_file_is_heard_in_its_place_in_the_song_wherever_the_song_is_started() {
    let (mut studio, player) = with_a_long_file(4);
    studio.run(Action::AddBlockOn { module: player, start: TICKS_PER_BEAT });
    let sound = song_from(&mut studio, 0, 3);
    assert_eq!(common::peak(&sound[..BEAT]), 0.0, "nothing before the block");
    assert!(is_the_file_from(&sound[BEAT..], 0), "the file from its first frame, where the block starts");

    // Started two beats into the block, the file is two beats in. It fades in.
    let sound = song_from(&mut studio, 3, 1);
    assert!(is_the_file_from(&sound[FADE..], 2 * BEAT + FADE));

    // Where the song was stopped, three beats into the file, the file fades out.
    let after = studio.sound(BEAT);
    assert!(after[0] > 0.9 * frame(3 * BEAT) && common::peak(&after[FADE..]) == 0.0);

    // It is not heard while a pattern plays by itself.
    studio.run(Action::SetSongMode(false));
    studio.run(Action::Play);
    assert_eq!(common::peak(&studio.sound(BEAT)), 0.0);
}

#[test]
fn trimming_the_start_of_a_block_leaves_the_file_where_it_was_in_the_song() {
    let (mut studio, player) = with_a_long_file(4);
    studio.run(Action::AddBlockOn { module: player, start: 2 * TICKS_PER_BEAT });
    let id = the_block(&studio).id;
    // A beat later: the first beat of the file is not heard.
    studio.run(Action::TrimBlock { id, start: 3 * TICKS_PER_BEAT, done: true });
    assert_eq!(the_block(&studio).offset, TICKS_PER_BEAT);
    let sound = song_from(&mut studio, 0, 4);
    assert_eq!(common::peak(&sound[..3 * BEAT]), 0.0);
    assert!(is_the_file_from(&sound[3 * BEAT + FADE..], BEAT + FADE));

    // Two beats earlier than that is before the file starts. A pattern would go round. A
    // file does not: the block is silent until the file starts.
    studio.run(Action::TrimBlock { id, start: TICKS_PER_BEAT, done: true });
    assert_eq!(the_block(&studio).offset, -TICKS_PER_BEAT);
    let sound = song_from(&mut studio, 0, 4);
    assert_eq!(common::peak(&sound[..2 * BEAT]), 0.0);
    assert!(is_the_file_from(&sound[2 * BEAT..], 0));
}

#[test]
fn a_project_keeps_the_path_of_a_long_file_and_not_its_sound() {
    let (mut studio, player) = with_a_long_file(2);
    studio.run(Action::AddBlockOn { module: player, start: 0 });
    let project = studio.folder.join("song.noot");
    studio.run(Action::SaveAs(project.clone()));
    studio.app.wait();
    assert!(!studio.app.dirty(), "{}", studio.app.status);
    let (stored, gone) = noot_storage::samples(&project).unwrap();
    assert!(stored.is_empty() && gone.is_empty(), "no sound in the project file");

    // Opened again, it reads the file through once more and plays it from the disk.
    let mut studio = Studio::in_folder(studio.folder.clone());
    studio.run(Action::Open(project));
    studio.app.wait();
    assert_eq!(studio.app.long_file(player).map(|file| file.frames), Some(96_000));
    assert!(is_the_file_from(&song_from(&mut studio, 0, 2), 0));
}

#[test]
fn a_project_whose_long_file_has_gone_opens_and_says_which_file_is_missing() {
    let (mut studio, player) = with_a_long_file(2);
    studio.run(Action::AddBlockOn { module: player, start: 0 });
    let project = studio.folder.join("song.noot");
    studio.run(Action::SaveAs(project.clone()));
    studio.app.wait();
    std::fs::remove_file(studio.folder.join("long.wav")).unwrap();

    let mut studio = Studio::in_folder(studio.folder.clone());
    studio.run(Action::Open(project));
    studio.app.wait();
    assert_eq!(studio.app.dialog, None, "the project opens");
    assert!(studio.app.status.starts_with("long.wav was not found"), "{}", studio.app.status);
    assert!(studio.app.long_file(player).is_none() && studio.app.long_file_problem(player).is_some());
    assert_eq!(common::peak(&song_from(&mut studio, 0, 2)), 0.0, "the player is silent");

    // With the file loaded into the slot again, from wherever it now is, it plays as before.
    let path = counting_file(&studio, 2);
    studio.run(Action::LoadSample { module: player, slot: 0, path });
    studio.app.wait();
    assert!(studio.app.long_file_problem(player).is_none());
    assert!(is_the_file_from(&song_from(&mut studio, 0, 2), 0));
}

#[test]
fn a_long_file_is_not_opened_in_the_sample_editor() {
    let (mut studio, player) = with_a_long_file(1);
    studio.run(Action::EditSample { module: player, slot: 0 });
    assert!(studio.app.view.sample.is_none());
    assert_eq!(studio.app.status, "A long file is played from the disk, and is not edited here");
}
