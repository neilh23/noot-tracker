//! AutoNoot in the engine: a recording of a voice, put on the notes of the key, of a pattern
//! and of the keys that are played.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_core::{Sample, TICKS_PER_BEAT};
use noot_doc::{Cell, Effect, Id, Note, SampleRef, SungNote};
use noot_dsp::found::{find, hz_of};
use noot_dsp::voice::{Buzz, Resonance};
use noot_engine::LiveNote;
use noot_module_api::table;
use noot_modules::{AutoNoot, autonoot};
use std::sync::Arc;

/// "Ah", sung for four seconds, which are eight beats: the notes 57.3, 60.2, 63.8 and 60.2 for
/// two beats each, with a short gap after each.
const SUNG: [f32; 4] = [57.3, 60.2, 63.8, 60.2];

fn recording() -> Vec<f32> {
    let (mut buzz, mut mouth) = (Buzz::default(), [Resonance::default(); 3]);
    for (one, (hz, wide)) in mouth.iter_mut().zip([(730.0, 80.0), (1090.0, 100.0), (2440.0, 160.0)]) {
        one.set(hz, wide, RATE as f32);
    }
    let frame = |n: usize| {
        let quiet = n % (2 * BEAT) > 2 * BEAT - 2400;
        let source = buzz.next((hz_of(SUNG[n / (2 * BEAT)]) / RATE) as f32, 0.7, 0.0);
        mouth.iter_mut().fold(if quiet { 0.0 } else { source }, |sound, one| one.next(sound)) * 0.3
    };
    (0..8 * BEAT).map(frame).collect()
}

/// An AutoNoot with that recording, wired to the output, with an empty pattern of eight beats
/// at four rows to the beat. Gives (rig, module, pattern).
fn voice(settings: &[(usize, f32)]) -> (Rig, Id, Id) {
    let mut rig = Rig::new();
    let module = rig.add(table::<AutoNoot>());
    let sample = Sample { channels: 1, rate: RATE, bits: 32, data: recording(), state: Vec::new() };
    rig.samples.insert("ah".into(), Arc::new(sample));
    let slot = SampleRef { hash: "ah".into(), name: "ah.wav".into(), ..Default::default() };
    rig.edit(|e| e.change_module(module, |m| m.samples[0] = Some(slot)).unwrap());
    settings.iter().for_each(|(param, value)| rig.set(module, *param, *value));
    let pattern = rig.pattern(module, 32, 4, &[]);
    (rig, module, pattern)
}

fn write(rig: &mut Rig, pattern: Id, cells: &[(usize, u32, Cell)]) {
    let tracks = cells.iter().map(|cell| cell.0 + 1).max().unwrap_or(1);
    rig.edit(|e| {
        e.change_pattern(pattern, |p| p.tracks.resize(tracks, Default::default())).unwrap();
        cells.iter().for_each(|(track, row, cell)| e.set_cells(pattern, *track, vec![(*row, *cell)]).unwrap());
    });
}

/// The pitch in the middle of each beat of a sound: 0 where there is none.
fn pitches(sound: &[f32]) -> Vec<f32> {
    let found = find(sound, RATE);
    let middle = |beat: usize| found.pitch[((beat * BEAT + BEAT / 2) as f64 / found.hop) as usize];
    (0..sound.len() / BEAT).map(middle).collect()
}

fn near(heard: &[f32], wanted: &[f32]) -> bool {
    heard.len() == wanted.len() && heard.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 0.1)
}

#[test]
fn it_plays_along_with_its_pattern_as_it_was_sung() {
    let (mut rig, ..) = voice(&[]);
    rig.play();
    let heard = rig.run(8 * BEAT);
    let sung = recording();
    let power = |sound: &mut dyn Iterator<Item = f32>| sound.map(|x| x * x).sum::<f32>();
    let off = power(&mut sung.iter().zip(&heard).map(|(a, b)| a - b)) / power(&mut sung.iter().copied());
    assert!(off < 0.01, "{} dB below it", -10.0 * off.log10());
    // And again, from the top, as the pattern goes round.
    assert!(near(&pitches(&rig.run(3 * BEAT)), &[57.3, 57.3, 60.2]));
}

#[test]
fn a_new_one_is_at_its_volume_from_the_first_frame_and_is_not_faded_in() {
    // One module plays the pattern with the first frames that it makes. The other was silent
    // for a second before. The engine lets the sound of a new link in over its first frames,
    // so the level is taken after those, to the end of the first hundredth of a second.
    let level = |sound: &[f32]| sound[noot_engine::FADE..480].iter().map(|x| x * x).sum::<f32>().sqrt();
    let (mut new, ..) = voice(&[]);
    assert!(new.sync().unwrap());
    new.controller.play(0);
    let new = level(&new.run(BEAT));
    let (mut later, ..) = voice(&[]);
    assert!(later.sync().unwrap());
    later.run(2 * BEAT);
    later.controller.play(0);
    let later = level(&later.run(BEAT));
    assert!(later > 0.001 && (new / later - 1.0).abs() < 0.02, "{new} against {later}");
}

#[test]
fn its_volume_glides_to_where_it_is_turned() {
    let level = |sound: &[f32]| sound.iter().map(|x| x * x).sum::<f32>().sqrt();
    let (mut rig, module, _) = voice(&[]);
    rig.play();
    let before = level(&rig.run(BEAT)[BEAT - 96..]);
    rig.set(module, autonoot::VOLUME, -60.0);
    assert!(rig.sync().unwrap());
    let after = rig.run(4896);
    assert!(level(&after[..96]) > 0.5 * before, "no step down at once, which would click");
    assert!(level(&after[4800..]) < 0.01 * before, "down after a tenth of a second");
}

#[test]
fn played_from_the_middle_it_is_in_the_middle_of_the_recording() {
    let (mut rig, ..) = voice(&[]);
    assert!(rig.sync().unwrap());
    rig.run(1024);
    rig.controller.play(4 * TICKS_PER_BEAT);
    assert!(near(&pitches(&rig.run(4 * BEAT)), &[63.8, 63.8, 60.2, 60.2]));
}

#[test]
fn every_note_is_put_right_as_far_as_it_is_told_to_the_nearest_of_all_or_of_the_key() {
    let heard = |correct: f32, key: Option<noot_music::Key>| {
        let (mut rig, ..) = voice(&[(autonoot::CORRECT, correct)]);
        rig.edit(|e| e.set_key(key, false).unwrap());
        rig.play();
        let all = pitches(&rig.run(8 * BEAT));
        [all[0], all[2], all[4], all[6]]
    };
    assert!(near(&heard(0.0, None), &SUNG));
    assert!(near(&heard(0.5, None), &[57.15, 60.1, 63.9, 60.1]));
    assert!(near(&heard(1.0, None), &[57.0, 60.0, 64.0, 60.0]));
    // In C minor there is no A and no E.
    let minor = noot_music::Key { home: 0, scale: noot_music::SCALES.iter().position(|s| s.name == "Minor").unwrap() };
    assert!(near(&heard(1.0, Some(minor)), &[58.0, 60.0, 63.0, 60.0]), "{:?}", heard(1.0, Some(minor)));
}

#[test]
fn the_notes_of_a_pattern_say_which_pitch_it_has_from_there_on() {
    let by_pattern = |held: f32| {
        let (mut rig, _, pattern) =
            voice(&[(autonoot::TUNED_BY, autonoot::BY_A_PATTERN), (autonoot::SPEED, 0.0), (autonoot::HELD, held)]);
        let off = Cell { note: Note::Off, ..Cell::default() };
        write(&mut rig, pattern, &[(0, 4, note(55)), (0, 12, note(67)), (0, 20, off)]);
        rig.play();
        pitches(&rig.run(8 * BEAT))
    };
    // Beats 1 and 2 hold one note, and 3 and 4 the other, whatever was sung.
    assert!(near(&by_pattern(autonoot::NEAREST), &[57.0, 55.0, 55.0, 67.0, 67.0, 64.0, 60.0, 60.0]));
    assert!(near(&by_pattern(autonoot::AS_SUNG), &[57.3, 55.0, 55.0, 67.0, 67.0, 63.8, 60.2, 60.2]));
    assert!(near(&by_pattern(autonoot::SILENT), &[0.0, 55.0, 55.0, 67.0, 67.0, 0.0, 0.0, 0.0]));
}

#[test]
fn the_voice_takes_as_long_to_a_new_note_as_speed_says_or_as_a_glide_says() {
    let quarter = |speed: f32, glide: Option<u8>| {
        let (mut rig, _, pattern) = voice(&[(autonoot::TUNED_BY, autonoot::BY_A_PATTERN), (autonoot::SPEED, speed)]);
        let effect = glide.map(|value| Effect { command: autonoot::GLIDE, value });
        write(&mut rig, pattern, &[(0, 0, note(57)), (0, 4, Cell { effect, ..note(69) })]);
        rig.play();
        let found = find(&rig.run(2 * BEAT), RATE);
        // How high it is a tenth of a second after the new note.
        found.pitch[(1.0 / 2.0 * 200.0) as usize + 20]
    };
    assert!((quarter(0.0, None) - 69.0).abs() < 0.1);
    let slow = quarter(500.0, None);
    assert!(slow > 62.0 && slow < 67.5, "{slow}");
    let glided = quarter(0.0, Some(0x40));
    assert!((glided - slow).abs() < 1.0, "a glide of a beat is 500 ms: {glided} {slow}");
}

/// How strong a note is in the middle of a beat of a sound.
fn level(sound: &[f32], beat: usize, step: f32) -> f64 {
    let sound = &sound[beat * BEAT + BEAT / 4..][..BEAT / 2];
    let turn = |n: usize| std::f64::consts::TAU * hz_of(step) * n as f64 / RATE;
    let sum = |part: fn(f64) -> f64| sound.iter().enumerate().map(|(n, x)| *x as f64 * part(turn(n))).sum::<f64>();
    sum(f64::cos).hypot(sum(f64::sin)) / sound.len() as f64
}

#[test]
fn a_second_track_sings_the_same_recording_in_harmony_while_it_holds_a_note() {
    let (mut rig, _, pattern) = voice(&[(autonoot::TUNED_BY, autonoot::BY_A_PATTERN), (autonoot::SPEED, 0.0)]);
    let off = Cell { note: Note::Off, ..Cell::default() };
    write(&mut rig, pattern, &[(0, 0, note(60)), (1, 0, note(64)), (1, 4, off)]);
    rig.play();
    let sound = rig.run(2 * BEAT);
    let level = |beat: usize, step: f32| level(&sound, beat, step);
    assert!(level(0, 60.0) > 0.002 && level(0, 64.0) > 0.002);
    assert!(level(1, 60.0) > 0.002 && level(1, 64.0) < 0.001, "{} {}", level(1, 60.0), level(1, 64.0));
}

#[test]
fn tuned_by_its_own_notes_it_is_layered_by_the_tracks_after_the_first_and_by_the_keys() {
    let (mut rig, module, pattern) = voice(&[(autonoot::SPEED, 0.0)]);
    let off = Cell { note: Note::Off, ..Cell::default() };
    // The first track has no say in this. The others sing along, all from the same place.
    write(
        &mut rig,
        pattern,
        &[
            (0, 0, note(50)),
            (1, 0, note(64)),
            (2, 0, note(67)),
            (1, 4, off),
            (2, 4, only(autonoot::JUMP, 2)),
            (2, 8, off),
        ],
    );
    rig.play();
    let sound = rig.run(3 * BEAT);
    let loud = |beat: usize| [50.0, 57.3, 63.8, 64.0, 67.0].map(|step| level(&sound, beat, step) > 0.002);
    assert_eq!(loud(0), [false, true, false, true, true]);
    assert_eq!(loud(1)[..2], [false, false], "the jump is for all of them");
    assert!(loud(1)[4]);
    assert_eq!(loud(2)[3..], [false, false]);

    let key =
        |step, on| LiveNote { module, on, key: step as u32, step, velocity: 1.0, slot: 0, at: None, effect: None };
    rig.notes.push(key(72, true)).unwrap();
    let sound = rig.run(BEAT);
    assert!(level(&sound, 0, 72.0) > 0.002);
}

#[test]
fn a_glide_is_for_the_note_of_its_own_track() {
    let (mut rig, _, pattern) = voice(&[(autonoot::TUNED_BY, autonoot::BY_A_PATTERN), (autonoot::SPEED, 0.0)]);
    let glide = Some(Effect { command: autonoot::GLIDE, value: 0xFF });
    let cells = [(0, 0, note(57)), (1, 0, note(69)), (0, 4, note(60)), (1, 4, Cell { effect: glide, ..note(76) })];
    write(&mut rig, pattern, &cells);
    rig.play();
    let sound = rig.run(2 * BEAT);
    assert!(level(&sound, 1, 60.0) > 0.002, "the first track is at its note at once");
    assert!(level(&sound, 1, 76.0) < 0.01, "the second is on its way");
    // With no glide it takes as long as Speed says, as the first track does.
    let after = |speed: f32| {
        let (mut rig, _, pattern) = voice(&[(autonoot::SPEED, speed)]);
        write(&mut rig, pattern, &[(1, 0, note(69)), (1, 4, note(76))]);
        rig.play();
        level(&rig.run(2 * BEAT), 1, 76.0)
    };
    assert!(after(500.0) < 0.3 * after(0.0), "{} {}", after(500.0), after(0.0));
}

#[test]
fn it_keeps_to_the_tempo_of_the_song_at_the_same_pitch_unless_it_is_told_not_to() {
    for (follow, wanted) in [(1.0, [57.3, 60.2, 63.8, 60.2]), (0.0, [57.3, 57.3, 60.2, 60.2])] {
        let (mut rig, ..) = voice(&[(autonoot::FOLLOW, follow), (autonoot::SUNG_AT, 120.0)]);
        rig.edit(|e| e.set_project("Test", 240.0));
        rig.play();
        assert!(near(&pitches(&rig.run(4 * BEAT)), &wanted), "follow {follow}");
    }
}

#[test]
fn an_effect_goes_to_a_bar_of_the_recording_and_another_lets_the_voice_go() {
    let (mut rig, _, pattern) = voice(&[(autonoot::TUNED_BY, autonoot::BY_A_PATTERN), (autonoot::SPEED, 0.0)]);
    let with = |command: char, value: u8| Cell { effect: Some(Effect { command, value }), ..note(62) };
    write(
        &mut rig,
        pattern,
        &[(0, 0, with(autonoot::LET_GO, 0)), (0, 4, with(autonoot::JUMP, 2)), (0, 8, with(autonoot::LET_GO, 0))],
    );
    rig.play();
    // The second bar of the recording starts with 63.8, and has come to its second beat.
    let first = pitches(&rig.run(8 * BEAT));
    assert!(near(&first[..5], &[57.3, 62.0, 63.8, 60.2, 60.2]), "{first:?}");
    assert!(near(&pitches(&rig.run(BEAT)), &[57.3]), "the next time round it starts at its start");
}

/// A cell with nothing but an effect.
fn only(command: char, value: u8) -> Cell {
    Cell { effect: Some(Effect { command, value }), ..Cell::default() }
}

/// Marks places in the recording, at these beats: the first of them is place 2.
fn mark(rig: &mut Rig, module: Id, beats: &[f64]) {
    let slices = beats.iter().map(|beat| (beat * BEAT as f64) as u32).collect();
    rig.edit(|e| e.change_module(module, |m| m.samples[0].as_mut().unwrap().slices = slices).unwrap());
}

#[test]
fn an_effect_with_no_note_goes_to_a_place_that_is_marked_or_to_a_bar() {
    // With the notes of a pattern, and with its own.
    for tuned_by in [autonoot::BY_A_PATTERN, autonoot::BY_ITS_NOTES] {
        let (mut rig, module, pattern) = voice(&[(autonoot::TUNED_BY, tuned_by), (autonoot::HELD, autonoot::AS_SUNG)]);
        mark(&mut rig, module, &[2.0, 5.0]);
        let cells = [
            (0, 4, only(autonoot::PLACE, 3)),
            (0, 8, only(autonoot::PLACE, 1)),
            (1, 12, only(autonoot::PLACE, 2)),
            (0, 16, only(autonoot::PLACE, 9)),
            (0, 24, only(autonoot::JUMP, 2)),
        ];
        write(&mut rig, pattern, &cells);
        rig.play();
        // Place 3 is in the note 63.8. There is no place 9, so the recording just goes on.
        let wanted = [57.3, 63.8, 57.3, 60.2, 60.2, 63.8, 63.8, 63.8];
        let heard = pitches(&rig.run(8 * BEAT));
        assert!(near(&heard, &wanted), "{heard:?}");
        assert!(near(&pitches(&rig.run(BEAT)), &[57.3]), "the next time round it starts at its start");
    }
}

#[test]
fn played_from_a_row_after_a_jump_it_is_where_the_jump_took_it() {
    let (mut rig, module, pattern) = voice(&[]);
    mark(&mut rig, module, &[2.0]);
    write(&mut rig, pattern, &[(0, 4, only(autonoot::JUMP, 2)), (0, 8, only(autonoot::PLACE, 2))]);
    assert!(rig.sync().unwrap());
    rig.run(1024);
    let mut from = |beat: i64, beats: usize| {
        rig.controller.play(beat * TICKS_PER_BEAT);
        pitches(&rig.run(beats * BEAT))
    };
    // Beat 2 goes on from the third beat of the recording: beat 5 is a beat into its third note.
    assert!(near(&from(5, 2), &[63.8, 60.2]));
    assert!(near(&from(0, 3), &[57.3, 63.8, 60.2]), "and before the jump it is where it was");
}

#[test]
fn in_the_song_a_jump_ends_with_its_block_and_one_before_the_start_of_a_block_counts() {
    let (mut rig, _, pattern) = voice(&[]);
    write(&mut rig, pattern, &[(0, 4, only(autonoot::JUMP, 2))]);
    rig.block(pattern, 0, 2);
    rig.block(pattern, 2, 2);
    // This one starts two beats into the pattern, which is after the jump.
    let last = rig.block(pattern, 4, 2);
    rig.edit(|e| e.change_block(last, |block| block.offset = 2 * TICKS_PER_BEAT).unwrap());
    rig.play_song();
    let heard = pitches(&rig.run(6 * BEAT));
    assert!(near(&heard, &[57.3, 63.8, 57.3, 63.8, 63.8, 60.2]), "{heard:?}");
}

#[test]
fn a_jump_makes_no_click() {
    let (mut rig, _, pattern) = voice(&[]);
    write(&mut rig, pattern, &[(0, 6, only(autonoot::JUMP, 2))]);
    rig.play();
    let heard = rig.run(3 * BEAT);
    // It goes to a higher note, which moves faster by itself.
    let before = biggest_step(&heard[2 * BEAT..5 * BEAT / 2]);
    let at = biggest_step(&heard[3 * BEAT / 2 - 1000..3 * BEAT / 2 + 1000]);
    assert!(at < 1.2 * before, "{at} {before}");
}

#[test]
fn set_to_start_on_a_note_it_starts_from_the_top_with_each_note_after_a_gap() {
    let (mut rig, _, pattern) = voice(&[
        (autonoot::TUNED_BY, autonoot::BY_A_PATTERN),
        (autonoot::SPEED, 0.0),
        (autonoot::STARTS, autonoot::ON_A_NOTE),
        (autonoot::HELD, autonoot::AS_SUNG),
    ]);
    let off = Cell { note: Note::Off, ..Cell::default() };
    write(&mut rig, pattern, &[(0, 4, note(50)), (0, 8, off), (0, 20, note(52)), (0, 24, off)]);
    rig.play();
    let heard = pitches(&rig.run(8 * BEAT));
    // It starts in beat 1 and is let go of in beat 2. It starts again in beat 5.
    assert!(near(&heard, &[0.0, 50.0, 57.3, 60.2, 60.2, 52.0, 57.3, 60.2]), "{heard:?}");
}

#[test]
fn set_to_start_on_a_note_it_ends_with_the_block_of_its_pattern_wherever_that_ends() {
    let (mut rig, _, pattern) = voice(&[
        (autonoot::TUNED_BY, autonoot::BY_A_PATTERN),
        (autonoot::SPEED, 0.0),
        (autonoot::STARTS, autonoot::ON_A_NOTE),
        (autonoot::HELD, autonoot::AS_SUNG),
    ]);
    write(&mut rig, pattern, &[(0, 4, note(50))]);
    // The block ends 24 frames after beat 3: not where one chunk of sound ends and the next
    // starts.
    let block = rig.block(pattern, 0, 3);
    rig.edit(|e| e.change_block(block, |block| block.length += TICKS_PER_BEAT / 1000).unwrap());
    rig.play_song();
    let heard = rig.run(6 * BEAT);
    assert!(peak(&heard[2 * BEAT..3 * BEAT]) > 0.01, "it plays in its block");
    assert_eq!(peak(&heard[4 * BEAT..]), 0.0, "and not after it");
}

#[test]
fn while_nothing_plays_a_key_plays_the_recording_for_as_long_as_it_is_held() {
    let (mut rig, module, _) = voice(&[(autonoot::TUNED_BY, autonoot::BY_A_PATTERN), (autonoot::SPEED, 0.0)]);
    assert!(rig.sync().unwrap());
    assert_eq!(peak(&rig.run(BEAT)), 0.0, "nothing plays it");
    let key = |on| LiveNote { module, on, key: 1, step: 65, velocity: 1.0, slot: 0, at: None, effect: None };
    rig.notes.push(key(true)).unwrap();
    assert!(near(&pitches(&rig.run(2 * BEAT)), &[65.0, 65.0]));
    rig.notes.push(key(false)).unwrap();
    rig.run(BEAT / 4);
    assert_eq!(peak(&rig.run(BEAT)), 0.0);
}

#[test]
fn in_a_part_that_was_put_together_its_first_own_track_is_its_first_voice() {
    let (mut rig, module, pattern) = voice(&[
        (autonoot::TUNED_BY, autonoot::BY_A_PATTERN),
        (autonoot::SPEED, 0.0),
        (autonoot::HELD, autonoot::SILENT),
    ]);
    let other = rig.add_alone(table::<Heard>());
    write(&mut rig, pattern, &[(0, 0, note(40)), (1, 0, note(62))]);
    let player = |p: &mut noot_doc::Pattern, track: usize, id| Arc::make_mut(&mut p.tracks[track]).player = Some(id);
    rig.edit(|e| e.change_pattern(pattern, |p| (player(p, 0, other), player(p, 1, module)).0).unwrap());
    rig.play();
    let heard = pitches(&rig.run(2 * BEAT));
    assert!(near(&heard, &[62.0, 62.0]), "one voice, and not the nearest note beside it: {heard:?}");
}

#[test]
fn in_the_song_it_goes_on_through_a_block_that_is_longer_than_its_pattern() {
    let (mut rig, _, pattern) = voice(&[]);
    rig.edit(|e| e.change_pattern(pattern, |p| p.rows = 16).unwrap());
    rig.block(pattern, 1, 8);
    rig.play_song();
    let heard = pitches(&rig.run(10 * BEAT));
    assert!(near(&heard, &[0.0, 57.3, 57.3, 60.2, 60.2, 63.8, 63.8, 60.2, 60.2, 0.0]), "{heard:?}");
}

#[test]
fn a_note_that_was_put_on_a_pitch_by_hand_is_heard_there_and_one_that_was_silenced_is_not_heard() {
    let (mut rig, module, _) = voice(&[(autonoot::CORRECT, 1.0)]);
    // The second note lasts from 1 to 2 seconds, and the third from 2 to 3.
    let by_hand = vec![
        SungNote { at: 1.5, pitch: Some(62.5), ..Default::default() },
        SungNote { at: 2.5, pitch: Some(50.0), silent: true, ..Default::default() },
    ];
    rig.edit(|e| e.change_module(module, |m| m.by_hand = by_hand).unwrap());
    rig.play();
    let heard = pitches(&rig.run(8 * BEAT));
    assert!(near(&heard, &[57.0, 57.0, 62.5, 62.5, 0.0, 0.0, 60.0, 60.0]), "{heard:?}");
    // And so it is heard when it is changed while it plays.
    rig.edit(|e| e.change_module(module, |m| m.by_hand.clear()).unwrap());
    rig.settle();
    let heard = pitches(&rig.run(8 * BEAT));
    assert!(heard[3..].iter().all(|pitch| *pitch > 0.0), "{heard:?}");
}

#[test]
fn a_note_whose_end_was_moved_lasts_for_longer_at_the_same_pitch_and_what_follows_is_in_its_place() {
    let (mut rig, module, _) = voice(&[]);
    // The second note lasts from 1 to 2 seconds. Its end is heard a second later, in place of
    // the first half of the third, which is sung twice as fast.
    let by_hand = vec![
        SungNote { at: 1.5, moved: [0.0, 0.5], ..Default::default() },
        SungNote { at: 2.5, moved: [0.5, 0.0], ..Default::default() },
    ];
    rig.edit(|e| e.change_module(module, |m| m.by_hand = by_hand).unwrap());
    rig.play();
    let heard = pitches(&rig.run(8 * BEAT));
    assert!(near(&heard, &[57.3, 57.3, 60.2, 60.2, 60.2, 63.8, 60.2, 60.2]), "{heard:?}");
}

#[test]
fn a_stereo_recording_at_another_rate_is_heard_on_its_sides_at_the_right_pitch_and_speed() {
    let (mut rig, module, _) = voice(&[]);
    rig.set(module, autonoot::CORRECT, 1.0);
    // The same recording at 44.1 kHz, with the right side at half the level of the left.
    let sung = recording();
    let frames = sung.len() * 441 / 480;
    let left = (0..frames).map(|n| {
        let at = n as f64 * 480.0 / 441.0;
        let (whole, part) = (at as usize, at.fract() as f32);
        sung[whole] + (sung.get(whole + 1).unwrap_or(&0.0) - sung[whole]) * part
    });
    let left: Vec<f32> = left.collect();
    let data = left.iter().copied().chain(left.iter().map(|x| x * 0.5)).collect();
    rig.samples
        .insert("wide".into(), Arc::new(Sample { channels: 2, rate: 44_100.0, bits: 32, data, state: Vec::new() }));
    let slot = SampleRef { hash: "wide".into(), name: "wide.wav".into(), ..Default::default() };
    rig.edit(|e| e.change_module(module, |m| m.samples[0] = Some(slot)).unwrap());
    rig.play();
    let sound = rig.stereo(8 * BEAT);
    let [left, right] = [0, 1].map(|side| sound.iter().skip(side).step_by(2).copied().collect::<Vec<_>>());
    let heard = pitches(&left);
    assert!(near(&heard, &[57.0, 57.0, 60.0, 60.0, 64.0, 64.0, 60.0, 60.0]), "{heard:?}");
    let power = |sound: &[f32]| sound.iter().map(|x| x * x).sum::<f32>().sqrt();
    assert!((power(&right) / power(&left) - 0.5).abs() < 0.01);
}

#[test]
fn a_note_keeps_as_much_of_its_vibrato_as_its_own_setting_says() {
    // One note of two seconds with vibrato of half a semitone.
    let (mut rig, module, _) = voice(&[]);
    let mut turn = 0.0f64;
    let frame = |n: usize| {
        let vibrato = 0.5 * (std::f64::consts::TAU * 5.5 * n as f64 / RATE).sin();
        turn = (turn + hz_of(60.0 + vibrato as f32) / RATE).fract();
        (turn - 0.5) as f32 * 0.5
    };
    let sample =
        Sample { channels: 1, rate: RATE, bits: 32, data: (0..4 * BEAT).map(frame).collect(), state: Vec::new() };
    rig.samples.insert("ah".into(), Arc::new(sample));
    let mut swing = |keeps: Option<f32>| {
        let hand = SungNote { at: 1.0, keeps: [keeps, None, None], ..Default::default() };
        rig.edit(|e| e.change_module(module, |m| m.by_hand = vec![hand]).unwrap());
        rig.play();
        let found = find(&rig.run(4 * BEAT), RATE);
        let held = &found.pitch[100..300];
        held.iter().fold(f32::MIN, |most, x| most.max(*x)) - held.iter().fold(f32::MAX, |least, x| least.min(*x))
    };
    let (all, half, none) = (swing(None), swing(Some(0.5)), swing(Some(0.0)));
    assert!((all - 1.0).abs() < 0.15 && (half - 0.5).abs() < 0.15 && none < 0.15, "{all} {half} {none}");
}
