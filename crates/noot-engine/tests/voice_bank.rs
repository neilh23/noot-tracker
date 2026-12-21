//! A module that sings with a voice bank: the engine opens the bank that the project names,
//! reads the lines of the module for that bank, and hands the module the pieces they need.
//! The banks are made here, of tones and noise.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_doc::{Id, SampleRef};
use noot_module_api::table;
use noot_modules::{Uta, uta};
use std::path::{Path, PathBuf};

// In a debug build, any allocation inside `assert_no_alloc` aborts the test run.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const A3: i32 = 57;
const A3_HZ: f64 = 220.0;

/// An empty folder for a bank.
fn folder(test: &str) -> PathBuf {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("noot-voice-bank-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

/// 400 ms of a vowel: a tone with one strong overtone, the third for "a" and the sixth for "i".
fn vowel(name: &str, hz: f64, level: f32) -> Vec<f32> {
    let strong = if name == "a" { 3.0 } else { 6.0 };
    let wave = |n: usize, times: f64| (std::f64::consts::TAU * hz * times * n as f64 / 44_100.0).sin();
    (0..17_640).map(|n| level * (0.6 * wave(n, 1.0) + 0.4 * wave(n, strong)) as f32).collect()
}

/// One folder of a bank: "a" and "i" as they were sung at a pitch, this loud, with a mark at
/// the end of each name. Each piece starts 20 ms into its recording and is 350 ms long.
fn recorded(bank: &Path, folder: &str, mark: &str, hz: f64, level: f32) {
    let folder = bank.join(folder);
    std::fs::create_dir_all(&folder).unwrap();
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut list = String::new();
    for name in ["a", "i"] {
        let mut wav = hound::WavWriter::create(folder.join(format!("{name}.wav")), spec).unwrap();
        vowel(name, hz, level).into_iter().for_each(|value| wav.write_sample((value * 32_767.0) as i16).unwrap());
        wav.finalize().unwrap();
        list += &format!("{name}.wav={name}{mark},20,80,-350,20,10\n");
    }
    std::fs::write(folder.join("oto.ini"), list).unwrap();
}

/// A bank with "a" and "i", sung at A3.
fn a_bank(test: &str) -> PathBuf {
    let bank = folder(test);
    recorded(&bank, "", "", A3_HZ, 0.5);
    bank
}

/// UtaNoot with a bank and a line of words in its first slot, at full volume and with a
/// steady pitch, and a pattern that holds one note for two beats.
fn sings(bank: &Path, line: &str, note_played: i32) -> (Rig, Id) {
    let mut rig = Rig::new();
    let singer = rig.add(table::<Uta>());
    let named = SampleRef { name: "bank".into(), file: bank.to_string_lossy().into(), ..Default::default() };
    let line = line.to_owned();
    rig.edit(|e| e.change_module(singer, |m| (m.samples[0], m.text) = (Some(named), vec![line])).unwrap());
    for (param, value) in [(uta::VOLUME, 0.0), (uta::VIBRATO, 0.0), (uta::DRIFT, 0.0)] {
        rig.set(singer, param, value);
    }
    rig.pattern(singer, 8, 4, &[(0, 0, note(note_played))]);
    (rig, singer)
}

/// How strong a tone of this pitch is in a sound.
fn tone(sound: &[f32], hz: f64) -> f32 {
    let turn = |n: usize| std::f64::consts::TAU * hz * n as f64 / RATE;
    let sum = |wave: fn(f64) -> f64| sound.iter().enumerate().map(|(n, x)| *x as f64 * wave(turn(n))).sum::<f64>();
    (2.0 * sum(f64::sin).hypot(sum(f64::cos)) / sound.len() as f64) as f32
}

fn hz_of(note: i32) -> f64 {
    440.0 * 2f64.powf((note - 69) as f64 / 12.0)
}

/// Half a second of what it sings, from a quarter of a second after the note starts.
fn held(rig: &mut Rig) -> Vec<f32> {
    rig.play();
    rig.run(36_000)[12_000..].to_vec()
}

#[test]
fn a_line_is_sung_with_the_pieces_of_the_bank_at_the_pitch_of_the_note() {
    for played in [A3, A3 + 7] {
        let bank = a_bank(&format!("sung-{played}"));
        let (mut rig, _) = sings(&bank, "a", played);
        let sound = held(&mut rig);
        assert!(tone(&sound, hz_of(played)) > 0.05, "note {played}: {}", tone(&sound, hz_of(played)));
        let other = hz_of(if played == A3 { A3 + 7 } else { A3 });
        assert!(tone(&sound, other) < 0.1 * tone(&sound, hz_of(played)), "and not at the pitch of the recording");
        std::fs::remove_dir_all(bank).unwrap();
    }
}

#[test]
fn the_words_say_which_pieces_and_can_change_while_it_plays() {
    let bank = a_bank("words");
    let (mut rig, singer) = sings(&bank, "a", A3);
    let third_and_sixth = |sound: &[f32]| (tone(sound, 3.0 * A3_HZ), tone(sound, 6.0 * A3_HZ));
    let (third, sixth) = third_and_sixth(&held(&mut rig));
    assert!(third > 4.0 * sixth, "\"a\" has a strong third overtone: {third} {sixth}");

    rig.edit(|e| e.change_module(singer, |m| m.text[0] = "i".into()).unwrap());
    rig.settle();
    // The pattern is two beats long: the note starts again at its top.
    let sound = rig.run(2 * BEAT + 36_000);
    let (third, sixth) = third_and_sixth(&sound[2 * BEAT + 12_000..]);
    assert!(sixth > 4.0 * third, "\"i\" has a strong sixth: {third} {sixth}");
    std::fs::remove_dir_all(bank).unwrap();
}

#[test]
fn a_slot_with_no_words_sings_a() {
    let bank = a_bank("no-words");
    let (mut rig, _) = sings(&bank, "", A3);
    let sound = held(&mut rig);
    assert!(tone(&sound, 3.0 * A3_HZ) > 4.0 * tone(&sound, 6.0 * A3_HZ) && tone(&sound, A3_HZ) > 0.05);
    std::fs::remove_dir_all(bank).unwrap();
}

#[test]
fn a_bank_that_is_not_there_is_silent_and_the_rest_of_the_project_plays() {
    let bank = folder("gone").join("no bank here");
    let (mut rig, _) = sings(&bank, "a", A3);
    let other = rig.add(table::<Steady>());
    rig.set(other, 0, 0.25);
    rig.play();
    let sound = rig.run(24_000);
    assert!(sound[12_000..].iter().all(|frame| (frame - 0.25).abs() < 1e-4), "only the other module is heard");
}

#[test]
fn recordings_at_two_pitches_are_each_sung_for_the_notes_near_the_pitch_they_were_sung_at() {
    // The same names an octave higher, in a folder with a mark. No map says which is for
    // which notes: the pitch that is found in each says so. A recording that is sung at the
    // pitch it was made at has its lowest tone and the strong third overtone of its "a", and
    // nothing an octave above the note. One that is sung an octave away from where it was
    // made does not: what is strong in it stays where it was recorded.
    let bank = a_bank("pitches");
    recorded(&bank, "High", "H", 2.0 * A3_HZ, 0.5);
    for played in [A3, A3 + 12] {
        let (mut rig, _) = sings(&bank, "a", played);
        let sound = held(&mut rig);
        let overtone = |times: f64| tone(&sound, times * hz_of(played));
        let (first, second, third) = (overtone(1.0), overtone(2.0), overtone(3.0));
        assert!(first > 0.05 && third > 0.4 * first && second < 0.2 * first, "note {played}: {first} {second} {third}");
    }
    std::fs::remove_dir_all(bank).unwrap();
}

#[test]
fn recordings_at_different_levels_are_sung_at_one_level() {
    // The recordings for the high notes are five times quieter than those for the low notes.
    let bank = a_bank("levels");
    recorded(&bank, "High", "H", 2.0 * A3_HZ, 0.1);
    let level = |played: i32| {
        let (mut rig, _) = sings(&bank, "a", played);
        tone(&held(&mut rig), hz_of(played))
    };
    let (low, high) = (level(A3), level(A3 + 12));
    assert!((high / low - 1.0).abs() < 0.2, "{low} {high}");
    std::fs::remove_dir_all(bank).unwrap();
}

#[test]
fn a_piece_with_no_pitch_in_it_is_a_quarter_as_loud_as_one_that_is_sung() {
    // A hiss that was recorded as loud as the vowels. Its name is no syllable: the line asks
    // for it by name.
    let bank = a_bank("hiss");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut wav = hound::WavWriter::create(bank.join("hiss.wav"), spec).unwrap();
    let mut luck = 12345u32;
    for _ in 0..17_640 {
        luck = luck.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        wav.write_sample((luck >> 16) as i16 / 2).unwrap();
    }
    wav.finalize().unwrap();
    let list = std::fs::read_to_string(bank.join("oto.ini")).unwrap();
    std::fs::write(bank.join("oto.ini"), list + "hiss.wav=sss,20,80,-350,20,10\n").unwrap();
    let loud = |line: &str| {
        let (mut rig, _) = sings(&bank, line, A3);
        let sound = held(&mut rig);
        (sound.iter().map(|x| x * x).sum::<f32>() / sound.len() as f32).sqrt()
    };
    let (sung, hiss) = (loud("a"), loud("/sss/"));
    assert!((hiss / sung - 0.25).abs() < 0.08, "{sung} {hiss}");
    std::fs::remove_dir_all(bank).unwrap();
}

#[test]
fn the_voice_setting_chooses_a_voice_of_the_bank() {
    // The map of the bank names the mark "N". The folder with the mark "S" is another voice,
    // which was recorded an octave higher. Sung at A3, what was its lowest tone is still
    // strong where it was recorded, an octave above the note. The usual voice has nothing
    // there.
    let bank = folder("voices");
    std::fs::write(bank.join("prefix.map"), "C1\t\tN\nB7\t\tN\n").unwrap();
    recorded(&bank, "Usual", "N", A3_HZ, 0.5);
    recorded(&bank, "Soft", "S", 2.0 * A3_HZ, 0.5);
    let at_the_note_and_an_octave_above = |voice: f32| {
        let (mut rig, singer) = sings(&bank, "a", A3);
        rig.set(singer, uta::VOICE, voice);
        let sound = held(&mut rig);
        (tone(&sound, A3_HZ), tone(&sound, 2.0 * A3_HZ))
    };
    let (at_the_note, above) = at_the_note_and_an_octave_above(0.0);
    assert!(at_the_note > 0.05 && at_the_note > 10.0 * above, "the usual voice: {at_the_note} {above}");
    let (at_the_note, above) = at_the_note_and_an_octave_above(1.0);
    assert!(above > at_the_note && above > 0.05, "the other voice: {at_the_note} {above}");
    // The bank has two voices: a third is its last.
    assert_eq!(at_the_note_and_an_octave_above(2.0), (at_the_note, above));
    std::fs::remove_dir_all(bank).unwrap();
}

#[test]
fn the_language_setting_says_what_the_words_of_a_line_are() {
    // The bank has the Japanese syllables "a" and "i". As Japanese, "i" is the syllable "i".
    // As English it is the word "I", which is sung as "a i" and is held on its "a".
    let bank = a_bank("language");
    let third_and_sixth = |language: f32| {
        let (mut rig, singer) = sings(&bank, "i", A3);
        rig.set(singer, uta::LANGUAGE, language);
        let sound = held(&mut rig);
        (tone(&sound, 3.0 * A3_HZ), tone(&sound, 6.0 * A3_HZ))
    };
    let (third, sixth) = third_and_sixth(0.0);
    assert!(sixth > 4.0 * third, "as the bank is, \"i\" has a strong sixth overtone: {third} {sixth}");
    assert_eq!(third_and_sixth(2.0), (third, sixth), "and so it is as Japanese");
    let (third, sixth) = third_and_sixth(1.0);
    assert!(third > 4.0 * sixth, "as English it is held on \"a\", with a strong third: {third} {sixth}");
    std::fs::remove_dir_all(bank).unwrap();
}
