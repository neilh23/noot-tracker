//! AutoNoot in a project: a recording is loaded, its notes are found, and a pattern is made of
//! them that says what is sung.

mod common;

use common::*;
use noot_app::{ALL_BEATS, Action, Cursor, KeyFor, KeyPicker};
use noot_doc::{Id, Note};
use noot_engine::found::hz_of;
use noot_modules::autonoot;
use std::f64::consts::TAU;

/// Four seconds of a tone with overtones, like a voice, which are eight beats at 120. The notes are a little off: 57.3 for a
/// beat, 60.2 for two beats, a beat of silence, and 63.8 for two and a half beats.
const SUNG: [(f64, f64, f32); 3] = [(0.0, 1.0, 57.3), (1.0, 3.0, 60.2), (4.0, 6.5, 63.8)];
const BEAT: usize = RATE / 2;

fn recording() -> Vec<f32> {
    let mut turn = 0.0;
    let frame = |n: usize| {
        let beat = n as f64 / BEAT as f64;
        let Some((.., pitch)) = SUNG.iter().find(|(from, to, _)| (*from..*to).contains(&beat)) else { return 0.0 };
        turn += hz_of(*pitch) / RATE as f64;
        (1..=8).map(|over| (TAU * turn * over as f64).sin() / over as f64).sum::<f64>() as f32 * 0.3
    };
    (0..8 * BEAT).map(frame).collect()
}

/// An AutoNoot linked to the output, with that recording loaded from "verse.wav".
fn with_a_voice(tempo: f64) -> (Studio, Id) {
    let mut studio = Studio::new();
    studio.run(Action::SetTempo { tempo, done: true });
    let module = studio.add_wired("noot.vocalnoot");
    let path = studio.folder.join("verse.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE as u32,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut wav = hound::WavWriter::create(&path, spec).unwrap();
    recording().into_iter().for_each(|x| wav.write_sample(x).unwrap());
    wav.finalize().unwrap();
    studio.run(Action::LoadSample { module, slot: 0, path });
    studio.app.wait();
    studio.settle();
    (studio, module)
}

/// The notes of the first track: the row, the note and the delay of each.
fn written(studio: &Studio) -> Vec<(u32, Note, Option<u8>)> {
    let pattern = studio.app.pattern().unwrap();
    pattern.tracks[0].cells.iter().map(|(row, cell)| (*row, cell.note, cell.delay)).collect()
}

#[test]
fn the_notes_of_a_recording_are_found_when_it_is_loaded_and_it_is_taken_to_be_in_the_tempo_of_the_song() {
    let (mut studio, id) = with_a_voice(96.0);
    let module = studio.app.doc().module(id).unwrap().clone();
    assert_eq!(module.params[autonoot::SUNG_AT], 96.0);
    let voice = studio.app.voice(&module).unwrap();
    let found: Vec<f32> = voice.notes().notes.iter().map(|note| (note.pitch * 10.0).round() / 10.0).collect();
    assert_eq!(found, [57.3, 60.2, 63.8]);
    studio.run(Action::Undo);
    studio.settle();
    let module = studio.app.doc().module(id).unwrap().clone();
    assert_eq!(module.params[autonoot::SUNG_AT], 120.0, "one step");
    assert!(studio.app.voice(&module).is_none());
}

#[test]
fn a_pattern_is_made_of_its_notes_on_the_nearest_notes_of_the_key() {
    let (mut studio, module) = with_a_voice(120.0);
    studio.run(Action::PatternOfVoice(module));
    let pattern = studio.app.pattern().unwrap().clone();
    assert_eq!((pattern.name.as_str(), pattern.rows, pattern.rows_per_beat), ("verse", 32, 4));
    let notes = [(0, Note::On(57), None), (4, Note::On(60), None), (12, Note::Off, None)];
    let last = [(16, Note::On(64), None), (26, Note::Off, None)];
    assert_eq!(written(&studio), [&notes[..], &last].concat());
    assert_eq!(studio.app.doc().looped(module), Some(pattern.id));
    assert_eq!(studio.app.doc().module(module).unwrap().params[autonoot::TUNED_BY], autonoot::BY_A_PATTERN);
    studio.run(Action::Undo);
    assert!(studio.app.doc().patterns.is_empty(), "one step");
}

#[test]
fn the_notes_fill_a_track_of_the_pattern_in_the_editor_from_the_bar_the_recording_starts_at() {
    let (mut studio, module) = with_a_voice(120.0);
    studio.run(Action::PatternOfVoice(module));
    studio.run(Action::SetParam { module, param: autonoot::FROM_BAR, value: 2.0, done: true });
    studio.settle();
    studio.run(Action::FillFromVoice);
    assert_eq!(written(&studio), [(0, Note::On(64), None), (10, Note::Off, None)]);
}

#[test]
fn filling_a_track_of_a_variation_leaves_the_notes_of_its_original_as_they_were() {
    let (mut studio, module) = with_a_voice(120.0);
    studio.run(Action::PatternOfVoice(module));
    let original = studio.app.pattern().unwrap().id;
    let before = written(&studio);
    studio.run(Action::AddVariationHere);
    assert_ne!(studio.app.pattern().unwrap().id, original);
    studio.run(Action::SetParam { module, param: autonoot::FROM_BAR, value: 2.0, done: true });
    studio.settle();
    studio.run(Action::FillFromVoice);
    // A row of the original that the variation has emptied is a cell with no note in it.
    let notes: Vec<_> = written(&studio).into_iter().filter(|(_, note, _)| *note != Note::None).collect();
    assert_eq!(notes, [(0, Note::On(64), None), (10, Note::Off, None)], "the variation has the new notes");
    studio.run(Action::SelectPattern(original));
    assert_eq!(written(&studio), before);
}

#[test]
fn a_note_that_is_sung_between_two_rows_has_a_delay() {
    let (mut studio, module) = with_a_voice(120.0);
    studio.run(Action::PatternOfVoice(module));
    // With a row to the beat, the last note ends in the middle of a row.
    studio.run(Action::SetRowsPerBeatAnyway(1));
    studio.run(Action::FillFromVoice);
    let cells = written(&studio);
    assert_eq!(cells[..4].iter().map(|(row, ..)| *row).collect::<Vec<_>>(), [0, 1, 3, 4]);
    let (row, note, delay) = cells[4];
    assert_eq!((row, note), (6, Note::Off));
    assert!((120..136).contains(&delay.unwrap()), "half a row is 80 in hex: {delay:?}");
}

#[test]
fn a_project_with_a_voice_opens_and_plays_it_again() {
    let (mut studio, module) = with_a_voice(120.0);
    studio.run(Action::PatternOfVoice(module));
    let file = studio.folder.join("song.noot");
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();
    studio.run(Action::Open(file));
    studio.app.wait();
    studio.settle();
    let module = studio.app.doc().module(module).unwrap().clone();
    assert_eq!(studio.app.voice(&module).unwrap().notes().notes.len(), 3);
    studio.run(Action::Play);
    assert!(studio.sound(BEAT).iter().any(|x| x.abs() > 0.05));
}

#[test]
fn a_track_holds_its_notes_until_the_next_one_or_a_note_off() {
    let (mut studio, module) = with_a_voice(120.0);
    studio.run(Action::PatternOfVoice(module));
    let pattern = studio.app.pattern().unwrap().clone();
    assert_eq!(studio.app.held_in(&pattern, 0), [(0.0, 1.0, 57), (1.0, 3.0, 60), (4.0, 6.5, 64)]);
}

#[test]
fn the_line_that_is_drawn_is_the_pitch_that_is_heard() {
    // Tuned by its notes, the second is put on a pitch by hand, and the last is silenced.
    for (tuned_by, speed, no_note) in [(0.0, 0.0, 0.0), (1.0, 0.0, 1.0), (1.0, 200.0, 0.0), (1.0, 80.0, 2.0)] {
        let (mut studio, id) = with_a_voice(120.0);
        studio.run(Action::PatternOfVoice(id));
        // The second note is sung three steps higher, and the third is not held.
        studio.run(Action::SetCursor { cursor: Cursor { row: 4, track: 0, part: 0 }, select: false });
        studio.run(Action::Transpose(3));
        studio.run(Action::SetCursor { cursor: Cursor { row: 16, track: 0, part: 0 }, select: false });
        studio.run(Action::Clear);
        let settings = [
            (autonoot::TUNED_BY, tuned_by),
            (autonoot::SPEED, speed),
            (autonoot::HELD, no_note),
            (autonoot::CORRECT, 0.5),
        ];
        for (param, value) in settings {
            studio.run(Action::SetParam { module: id, param, value, done: true });
        }
        // The second note starts later than it was sung, and lasts for longer.
        studio.run(Action::EditVoice(id));
        studio.run(Action::MoveNoteEnd { note: 1, which: 0, to: 150.0, done: true });
        studio.run(Action::MoveNoteEnd { note: 1, which: 1, to: 370.0, done: true });
        if tuned_by == autonoot::BY_ITS_NOTES {
            studio.run(Action::PutNoteOn { note: 1, pitch: 62.0, done: true });
            studio.run(Action::SelectVoiceNote(Some((0, 50.0))));
            studio.run(Action::KeepOfNote { which: 0, share: 0.0 });
            studio.run(Action::SilenceNote(2));
        }
        studio.settle();
        let (module, pattern) = (studio.app.doc().module(id).unwrap().clone(), studio.app.pattern().unwrap().clone());
        let voice = studio.app.voice(&module).unwrap();
        let drawn = studio.app.tuned(&module, &voice, &studio.app.held_in(&pattern, 0), ALL_BEATS);
        studio.run(Action::Play);
        let heard = noot_engine::found::find(&studio.sound(8 * BEAT), RATE as f64).pitch;
        // In the middle of the notes, where both have a pitch.
        for hop in [30, 60, 130, 160, 220, 260, 450, 550, 600] {
            let (drawn, heard) = (drawn[hop], heard[voice.heard(hop as f64) as usize]);
            assert!((drawn - heard).abs() < 0.3, "hop {hop}, {tuned_by} {speed} {no_note}: {drawn} {heard}");
        }
    }
}

#[test]
fn in_song_mode_the_notes_are_shown_in_the_key_of_the_place_where_the_recording_plays() {
    let (mut studio, id) = with_a_voice(120.0);
    let beats = noot_core::TICKS_PER_BEAT;
    let key = |studio: &mut Studio, of: KeyFor, name: &str| {
        studio.run(Action::ShowKeyPicker(of));
        let picker = studio.app.key_picker.unwrap();
        studio.run(Action::SetKeyPicker(KeyPicker { key: name.parse().unwrap(), chords: false, ..picker }));
        studio.run(Action::ChooseKey);
    };
    key(&mut studio, KeyFor::Song, "C major");
    key(&mut studio, KeyFor::New(8 * beats), "C minor");
    studio.run(Action::SetParam { module: id, param: autonoot::CORRECT, value: 1.0, done: true });
    // A block of eight beats that starts where the key changes.
    studio.run(Action::AddPattern(id));
    let pattern = studio.app.pattern().unwrap().id;
    studio.run(Action::AddBlock { pattern, start: 8 * beats });
    studio.settle();
    let shown = |studio: &Studio| {
        let module = studio.app.doc().module(id).unwrap();
        let tuned = studio.app.tuned(module, &studio.app.voice(module).unwrap(), &[], ALL_BEATS);
        [50, 200, 500].map(|hop| tuned[hop].round())
    };
    studio.run(Action::SetSongMode(false));
    assert_eq!(shown(&studio), [57.0, 60.0, 64.0]);
    studio.run(Action::SetSongMode(true));
    assert_eq!(shown(&studio), [58.0, 60.0, 63.0]);

    studio.run(Action::Play);
    studio.sound(8 * BEAT);
    let heard = noot_engine::found::find(&studio.sound(8 * BEAT), RATE as f64).pitch;
    assert_eq!([50, 200, 500].map(|hop| heard[hop].round()), shown(&studio));
}

#[test]
fn the_notes_of_a_phrase_with_words_are_found_syllable_by_syllable() {
    // VocalNoot sings it, with its consonants, its slides and its vibrato.
    let mut studio = Studio::new();
    let singer = studio.add_wired("noot.vocal");
    studio.run(Action::SingAllByNote { module: singer, on: false });
    let text = "Hello[C4:3] my[E4:2] sweet[G4:4] summer[F4:2] [D4:2]sky[C4:4]".into();
    studio.run(Action::SetWords { module: singer, slot: 0, text, done: true });
    studio.run(Action::AddPattern(singer));
    studio.run(Action::SetCursor { cursor: Cursor { row: 0, track: 0, part: 0 }, select: false });
    studio.run(Action::EnterNote(0));
    studio.settle();
    studio.run(Action::Play);
    let found = noot_engine::found::find(&studio.sound(7 * BEAT), RATE as f64);
    let pitches: Vec<f32> = found.notes(0.5).notes.iter().map(|note| note.pitch).collect();
    let wanted = [60.0, 60.0, 64.0, 67.0, 65.0, 60.0];
    assert_eq!(pitches.len(), wanted.len(), "{pitches:?}");
    assert!(pitches.iter().zip(wanted).all(|(found, sung)| (found - sung).abs() < 0.1), "{pitches:?}");
}

/// What was done to each note by hand: its pitch, and whether it is silenced.
fn by_hand(studio: &mut Studio, module: Id) -> Vec<Option<(Option<f32>, bool)>> {
    studio.settle();
    let module = studio.app.doc().module(module).unwrap().clone();
    let voice = studio.app.voice(&module).unwrap();
    voice.sung.by_hand.iter().map(|hand| hand.map(|hand| (hand.pitch, hand.silent))).collect()
}

#[test]
fn notes_are_put_on_a_pitch_silenced_and_put_back() {
    let (mut studio, module) = with_a_voice(120.0);
    studio.run(Action::EditVoice(module));
    for pitch in [60.0, 61.0, 62.0] {
        studio.run(Action::PutNoteOn { note: 1, pitch, done: pitch == 62.0 });
    }
    studio.run(Action::SilenceNote(2));
    assert_eq!(by_hand(&mut studio, module), [None, Some((Some(62.0), false)), Some((None, true))]);
    // A pattern that is made of the notes has them as they are now.
    studio.run(Action::PatternOfVoice(module));
    let cells = [(0, Note::On(57), None), (4, Note::On(62), None), (12, Note::Off, None)];
    assert_eq!(written(&studio), cells);
    studio.run(Action::Undo);

    studio.run(Action::SilenceNote(2));
    studio.settle();
    studio.run(Action::SelectVoiceNote(Some((1, 150.0))));
    studio.run(Action::KeepOfNote { which: 2, share: 0.4 });
    let hand = studio.app.doc().module(module).unwrap().by_hand.clone();
    assert_eq!((hand.len(), hand[0].keeps), (1, [None, None, Some(0.4)]));
    studio.run(Action::PutNoteBack(1));
    assert_eq!(by_hand(&mut studio, module), [None, None, None]);
    (0..3).for_each(|_| studio.run(Action::Undo));
    studio.run(Action::PutAllBack);
    assert_eq!(by_hand(&mut studio, module), [None, None, None]);
    (0..2).for_each(|_| studio.run(Action::Undo));
    assert_eq!(by_hand(&mut studio, module)[1], Some((Some(62.0), false)));
    studio.run(Action::Undo);
    assert_eq!(by_hand(&mut studio, module), [None, None, None], "a drag is one step");
}

#[test]
fn what_was_done_by_hand_stays_with_the_note_when_the_notes_are_split_again_and_goes_with_the_recording() {
    let (mut studio, module) = with_a_voice(120.0);
    studio.run(Action::EditVoice(module));
    studio.run(Action::PutNoteOn { note: 2, pitch: 65.0, done: true });
    studio.run(Action::SetParam { module, param: autonoot::SPLIT, value: 0.8, done: true });
    assert_eq!(by_hand(&mut studio, module).into_iter().flatten().collect::<Vec<_>>(), [(Some(65.0), false)]);
    let path = studio.folder.join("verse.wav");
    studio.run(Action::LoadSample { module, slot: 0, path });
    studio.app.wait();
    assert!(studio.app.doc().module(module).unwrap().by_hand.is_empty(), "it is for the recording that was there");
}

#[test]
fn the_page_with_the_notes_goes_closer_and_closes_with_its_recording() {
    let (mut studio, module) = with_a_voice(120.0);
    studio.run(Action::EditVoice(module));
    let shown = |studio: &Studio| studio.app.view.voice.as_ref().map(|view| view.shown);
    let (_, all) = shown(&studio).unwrap();
    assert!((795.0..=805.0).contains(&all), "four seconds");
    studio.run(Action::ShowInVoice { from: 700.0, to: 900.0 });
    assert_eq!(shown(&studio), Some((all - 200.0, all)), "not past the end");
    studio.run(Action::ShowInVoice { from: 100.0, to: 101.0 });
    assert_eq!(shown(&studio), Some((100.0, 200.0)), "half a second at the least");
    studio.run(Action::ClearSample { module, slot: 0 });
    assert_eq!(shown(&studio), None);
    studio.run(Action::EditVoice(module));
    assert_eq!(shown(&studio), None, "there is nothing to show");
}

#[test]
fn the_end_of_a_note_is_moved_in_time_and_the_note_that_meets_it_there_has_the_same_end() {
    let (mut studio, module) = with_a_voice(120.0);
    // Where each note is heard, from and to, in tens of hops.
    let heard = |studio: &mut Studio| {
        studio.settle();
        let module = studio.app.doc().module(module).unwrap().clone();
        let voice = studio.app.voice(&module).unwrap();
        let tens = |hop: usize| (voice.heard(hop as f64) / 10.0).round() as u32;
        voice.notes().notes.iter().map(|note| (tens(note.start), tens(note.end))).collect::<Vec<_>>()
    };
    let move_end = |studio: &mut Studio, note, which, to| {
        studio.run(Action::MoveNoteEnd { note, which, to, done: true });
    };
    assert_eq!(heard(&mut studio), [(0, 10), (10, 30), (40, 65)]);
    studio.run(Action::EditVoice(module));
    move_end(&mut studio, 1, 0, 150.0);
    move_end(&mut studio, 2, 1, 700.0);
    assert_eq!(heard(&mut studio), [(0, 15), (15, 30), (40, 70)]);
    // The other of the two notes moves it on from there.
    move_end(&mut studio, 0, 1, 120.0);
    assert_eq!(heard(&mut studio), [(0, 12), (12, 30), (40, 70)]);

    // Nothing is sung more than four times faster.
    move_end(&mut studio, 0, 1, 0.0);
    assert_eq!(heard(&mut studio)[..2], [(0, 3), (3, 30)]);
    move_end(&mut studio, 0, 1, 900.0);
    assert_eq!(heard(&mut studio)[..2], [(0, 25), (25, 30)]);

    // A note that is cut is heard as before, and so is one that is joined again.
    studio.run(Action::SelectVoiceNote(Some((0, 60.0))));
    studio.run(Action::CutNote);
    assert_eq!(heard(&mut studio), [(0, 15), (15, 25), (25, 30), (40, 70)]);
    studio.run(Action::JoinNote);
    assert_eq!(heard(&mut studio), [(0, 25), (25, 30), (40, 70)]);

    // A pattern that is made of the notes has them where they are heard.
    studio.run(Action::PutNoteBack(1));
    assert_eq!(heard(&mut studio), [(0, 10), (10, 30), (40, 70)]);
    move_end(&mut studio, 1, 0, 200.0);
    studio.settle();
    studio.run(Action::PatternOfVoice(module));
    let rows: Vec<_> = written(&studio).iter().map(|(row, ..)| *row).collect();
    assert_eq!(rows, [0, 8, 12, 16, 28]);
    studio.run(Action::PutAllBack);
    assert_eq!(heard(&mut studio), [(0, 10), (10, 30), (40, 65)]);
}

#[test]
fn a_note_is_cut_in_two_where_it_was_clicked_and_joined_to_the_next_and_keeps_what_was_done_by_hand() {
    let (mut studio, module) = with_a_voice(120.0);
    let places = |studio: &mut Studio| {
        studio.settle();
        let module = studio.app.doc().module(module).unwrap().clone();
        let voice = studio.app.voice(&module).unwrap();
        voice.notes().notes.iter().map(|note| (note.start + 5) / 10 * 10).collect::<Vec<_>>()
    };
    assert_eq!(places(&mut studio), [0, 100, 400]);
    studio.run(Action::EditVoice(module));
    studio.run(Action::PutNoteOn { note: 1, pitch: 62.0, done: true });
    studio.settle();
    studio.run(Action::SelectVoiceNote(Some((1, 200.0))));
    studio.run(Action::CutNote);
    assert_eq!(places(&mut studio), [0, 100, 200, 400]);
    let on_d = Some((Some(62.0), false));
    assert_eq!(by_hand(&mut studio, module), [None, on_d, on_d, None]);
    // Each half is a note of its own now.
    studio.run(Action::PutNoteOn { note: 2, pitch: 64.0, done: true });
    assert_eq!(by_hand(&mut studio, module), [None, on_d, Some((Some(64.0), false)), None]);
    studio.run(Action::JoinNote);
    assert_eq!(places(&mut studio), [0, 100, 400]);
    assert_eq!(by_hand(&mut studio, module), [None, on_d, None]);
    studio.run(Action::Undo);
    assert_eq!(places(&mut studio), [0, 100, 200, 400]);

    // The last note does not meet another, and a piece of a twentieth of a second is the least.
    studio.run(Action::SelectVoiceNote(Some((3, 403.0))));
    studio.run(Action::JoinNote);
    studio.run(Action::CutNote);
    assert_eq!(places(&mut studio), [0, 100, 200, 400]);
    assert_eq!(studio.app.status, "A note that short cannot be cut there");
    studio.run(Action::PutAllBack);
    assert_eq!(places(&mut studio), [0, 100, 400]);
}

/// The places that are marked in the recording, in hundredths of a beat.
fn places(studio: &Studio, module: Id) -> Vec<u32> {
    let slices = &studio.app.doc().module(module).unwrap().samples[0].as_ref().unwrap().slices;
    slices.iter().map(|at| (*at as f64 / BEAT as f64 * 100.0).round() as u32).collect()
}

/// Types an effect into the pattern in the editor.
fn effect(studio: &mut Studio, track: usize, row: u32, typed: &str) {
    studio.run(Action::SetCursor { cursor: Cursor { row, track, part: 3 }, select: false });
    typed.chars().for_each(|key| studio.run(Action::Type(key)));
}

/// Types an effect into the second effect column of a row of a track.
fn second_effect(studio: &mut Studio, track: usize, row: u32, typed: &str) {
    studio.run(Action::SetCursor { cursor: Cursor { row, track, part: noot_app::effect_part(1) }, select: false });
    typed.chars().for_each(|key| studio.run(Action::Type(key)));
}

/// The effects of a track, in whichever effect column: the row, and what is typed there.
fn effects(studio: &Studio, track: usize) -> Vec<(u32, String)> {
    let cells = &studio.app.pattern().unwrap().tracks[track].cells;
    let typed = |(row, cell): (&u32, &noot_doc::Cell)| {
        cell.effects().map(|effect| (*row, format!("{}{:02X}", effect.command, effect.value))).collect::<Vec<_>>()
    };
    cells.iter().flat_map(typed).collect()
}

/// Selects a note of the recording on the page, and marks it or takes its mark away.
fn mark(studio: &mut Studio, note: usize) {
    studio.run(Action::SelectVoiceNote(Some((note, 0.0))));
    studio.run(Action::MarkPlace);
    studio.settle();
}

#[test]
fn a_place_is_marked_at_the_start_of_a_note_and_moved_and_taken_away() {
    let (mut studio, module) = with_a_voice(120.0);
    studio.run(Action::EditVoice(module));
    mark(&mut studio, 0);
    assert!(places(&studio, module).is_empty() && studio.app.status.contains("P01"), "the start is a place already");
    mark(&mut studio, 2);
    assert!(studio.app.status.starts_with("P02"), "{}", studio.app.status);
    mark(&mut studio, 1);
    let close = |places: Vec<u32>, wanted: &[u32]| {
        places.len() == wanted.len() && places.iter().zip(wanted).all(|(a, b)| a.abs_diff(*b) <= 2)
    };
    assert!(close(places(&studio, module), &[100, 400]), "{:?}", places(&studio, module));
    // A beat is 100 hops here. It goes no further than the next one.
    studio.run(Action::MovePlace { place: 0, to: 150.0, done: true });
    assert!(close(places(&studio, module), &[150, 400]));
    studio.run(Action::MovePlace { place: 0, to: 700.0, done: true });
    assert!(close(places(&studio, module), &[400, 400]));
    studio.run(Action::Undo);
    mark(&mut studio, 1);
    assert!(close(places(&studio, module), &[400]), "the second time it is taken away");
    studio.run(Action::RemovePlace(0));
    assert!(places(&studio, module).is_empty());
}

#[test]
fn a_jump_keeps_its_place_when_one_is_marked_before_it() {
    let (mut studio, module) = with_a_voice(120.0);
    studio.run(Action::EditVoice(module));
    mark(&mut studio, 2);
    studio.run(Action::AddPattern(module));
    // One of the jumps is in the second effect column of its row.
    studio.run(Action::SetEffectColumns(2));
    second_effect(&mut studio, 1, 8, "P02");
    effect(&mut studio, 1, 12, "P01");
    // A variation has that jump from its original, and one of its own.
    studio.run(Action::AddVariationHere);
    effect(&mut studio, 0, 4, "P02");
    let wanted = |first: &str| [vec![(4, first.into())], vec![(8, first.into()), (12, "P01".into())]];
    let all = |studio: &Studio| [0, 1].map(|track| effects(studio, track));
    assert_eq!(all(&studio), wanted("P02"));
    mark(&mut studio, 1);
    assert_eq!(all(&studio), wanted("P03"));
    studio.run(Action::Undo);
    assert_eq!((all(&studio), places(&studio, module).len()), (wanted("P02"), 1), "one step");
    studio.run(Action::Redo);
    studio.run(Action::RemovePlace(0));
    assert_eq!(all(&studio), wanted("P02"));
}

#[test]
fn what_is_drawn_and_what_fills_a_track_goes_where_the_effects_go() {
    let (mut studio, id) = with_a_voice(120.0);
    studio.run(Action::EditVoice(id));
    mark(&mut studio, 1);
    studio.run(Action::PatternOfVoice(id));
    // The second phrase is sung again in place of the gap, and then the first. The second of
    // the two effects is in the second effect column of its row.
    studio.run(Action::SetEffectColumns(2));
    effect(&mut studio, 0, 12, "P02");
    second_effect(&mut studio, 0, 20, "O01");
    studio.settle();
    let (pattern, module) = (studio.app.pattern().unwrap().clone(), studio.app.doc().module(id).unwrap().clone());
    let voice = studio.app.voice(&module).unwrap();
    let stretches = studio.app.stretches(&pattern, &module, &voice);
    let there: Vec<_> = stretches.iter().map(|(beats, voice)| (beats.clone(), (voice.from * 10.0).round())).collect();
    // How far the beats of the recording are ahead of those of the pattern, in tenths.
    assert_eq!(there, [(0.0..3.0, 0.0), (3.0..5.0, -20.0), (5.0..8.0, -50.0)]);

    studio.run(Action::FillFromVoice);
    let notes: Vec<_> = written(&studio).into_iter().map(|(row, note, _)| (row, note)).collect();
    let on = |row, step| (row, Note::On(step));
    assert_eq!(notes, [on(0, 57), on(4, 60), on(12, 60), on(20, 57), on(24, 60)]);
    assert_eq!(effects(&studio, 0), [(12, "P02".into()), (20, "O01".into())], "the effects stay");

    studio.run(Action::Play);
    let heard = noot_engine::found::find(&studio.sound(8 * BEAT), RATE as f64).pitch;
    assert_eq!([50, 150, 350, 450, 550, 650].map(|hop| heard[hop].round()), [57.0, 60.0, 60.0, 60.0, 57.0, 60.0]);
}
