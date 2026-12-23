//! MIDI files: the notes of one read into the song, and the notes of the song written to one.

mod common;

use common::*;
use noot_app::{Action, Flag, Purpose, Selected, Tab};
use noot_core::TICKS_PER_BEAT;
use noot_doc::{ChangeTo, Id, Note};
use noot_storage::midi_file::{MidiFile, MidiNote, MidiTrack};
use std::path::{Path, PathBuf};

/// How many ticks a beat has in the files that are written here, and by the program.
const BEAT_OF_FILE: u64 = 960;

/// A note at a place in beats, with how many beats it lasts.
fn note(start: f64, length: f64, key: u8, velocity: u8) -> MidiNote {
    let ticks = |beats: f64| (beats * BEAT_OF_FILE as f64).round() as u64;
    MidiNote { start: ticks(start), key, length: ticks(length), velocity }
}

fn track(name: &str, channel: u8, notes: &[MidiNote]) -> MidiTrack {
    MidiTrack { name: name.into(), channel, notes: notes.to_vec() }
}

fn file(tracks: Vec<MidiTrack>) -> MidiFile {
    MidiFile { beat: BEAT_OF_FILE as u16, tracks, ..Default::default() }
}

/// Writes a MIDI file into the folder of the session and imports it.
fn import(studio: &mut Studio, file: &MidiFile) {
    let path = studio.folder.join("tune.mid");
    std::fs::write(&path, file.write()).unwrap();
    studio.run(Action::ImportMidi(path));
}

fn export(studio: &mut Studio) -> MidiFile {
    let path = studio.folder.join("out.mid");
    studio.run(Action::ExportMidi(path.clone()));
    studio.app.wait();
    assert!(studio.app.status.starts_with("Wrote out.mid: "), "{}", studio.app.status);
    MidiFile::read(&std::fs::read(path).unwrap()).unwrap()
}

fn module(studio: &Studio, name: &str) -> Id {
    studio.app.doc().modules.iter().find(|m| m.name == name).unwrap_or_else(|| panic!("there is no {name}")).id
}

/// The blocks of a module, as (the name of the pattern, from, to), in beats.
fn blocks(studio: &Studio, module: Id) -> Vec<(String, f64, f64)> {
    let doc = studio.app.doc();
    let beats = |tick: i64| tick as f64 / TICKS_PER_BEAT as f64;
    let lane = doc.lanes.iter().find(|lane| lane.module == module).unwrap();
    let name = |id: Id| doc.pattern(id).unwrap().name.clone();
    lane.blocks.iter().map(|b| (name(b.pattern), beats(b.start), beats(b.end()))).collect()
}

/// The same notes, each within two ticks of the file: a 480th of a beat.
fn are_the_same(a: &[MidiNote], b: &[MidiNote]) -> bool {
    let near = |a: u64, b: u64| a.abs_diff(b) <= 2;
    let same = |(a, b): (&MidiNote, &MidiNote)| {
        (a.key, a.velocity) == (b.key, b.velocity) && near(a.start, b.start) && near(a.length, b.length)
    };
    a.len() == b.len() && a.iter().zip(b).all(same)
}

#[test]
fn each_track_of_a_file_becomes_a_module_with_a_lane_of_blocks() {
    let mut studio = Studio::new();
    let riff = |bar: f64| [note(bar, 1.0, 36, 100), note(bar + 2.0, 0.5, 43, 127)];
    let bass: Vec<MidiNote> = (0..16).filter(|bar| *bar != 15).flat_map(|bar| riff(bar as f64 * 4.0)).collect();
    let mut tune = file(vec![track("Bass", 0, &bass), track("", 9, &[note(0.0, 0.1, 36, 90), note(1.0, 0.1, 38, 90)])]);
    tune.tempos = vec![(0, 96.0), (8 * BEAT_OF_FILE, 140.0)];
    import(&mut studio, &tune);
    assert_eq!(studio.app.status, "tune.mid: 2 parts, 32 notes");
    assert_eq!(studio.app.undo_label(), Some("Import tune.mid"), "one step");

    let (bass, drums) = (module(&studio, "Bass"), module(&studio, "Drums"));
    let doc = studio.app.doc();
    assert_eq!(doc.module(bass).unwrap().kind, "noot.synth");
    assert_eq!(doc.module(drums).unwrap().kind, "noot.drums", "channel 10 is the drums");
    assert!([bass, drums].iter().all(|id| doc.links.iter().any(|l| l.from == *id && l.to == studio.main_out())));
    assert_eq!(doc.tempo, 96.0);
    assert!(
        matches!(doc.changes[..], [change] if change.to == ChangeTo::Tempo(140.0) && change.tick == 8 * TICKS_PER_BEAT)
    );

    // Four bars to a pattern, and the same four bars are the same pattern.
    let name = |n: u32| format!("Pattern {n}");
    let expected = [(name(1), 0.0, 16.0), (name(1), 16.0, 32.0), (name(1), 32.0, 48.0), (name(2), 48.0, 64.0)];
    assert_eq!(blocks(&studio, bass), expected);
    let pattern = doc.patterns.iter().find(|p| p.module == bass).unwrap();
    assert_eq!((pattern.rows, pattern.rows_per_beat, pattern.tracks.len()), (64, 4, 1));
    let cells: Vec<_> = pattern.tracks[0].cells.iter().take(4).map(|(row, c)| (*row, c.note, c.volume)).collect();
    let written = [(0, Note::On(36), Some(100)), (4, Note::Off, None), (8, Note::On(43), None), (10, Note::Off, None)];
    assert_eq!(cells, written);

    studio.run(Action::SetSongMode(true));
    studio.settle();
    studio.run(Action::Play);
    assert!(peak(&studio.sound(BEAT)) > 0.05, "it can be played at once");
}

#[test]
fn a_file_with_thousands_of_tempo_changes_and_bars_is_taken_in_without_a_long_wait() {
    // A tempo that creeps up at every beat for 3000 beats, with a note in every bar.
    let mut studio = Studio::new();
    let notes: Vec<MidiNote> = (0..750).map(|bar| note(bar as f64 * 4.0, 1.0, 36 + (bar % 24) as u8, 100)).collect();
    let mut tune = file(vec![track("Bass", 0, &notes)]);
    tune.tempos = (0..3000).map(|beat| (beat * BEAT_OF_FILE, 90.0 + beat as f64 / 100.0)).collect();
    let started = std::time::Instant::now();
    import(&mut studio, &tune);
    // Added one at a time, each with a copy of all before it, this took 18 seconds. At once
    // it takes a few hundredths of one.
    assert!(started.elapsed().as_secs() < 5, "it took {:?}", started.elapsed());
    assert_eq!(studio.app.status, "tune.mid: 1 part, 750 notes");
    assert_eq!(studio.app.doc().changes.len(), 2999, "the first is the tempo of the song");
    assert_eq!(studio.app.doc().lanes[0].blocks.len(), 188, "four bars to a block");
}

#[test]
fn what_was_imported_is_exported_as_it_was() {
    let mut studio = Studio::new();
    let keys = [
        // A chord that is held for ten bars, and one that starts while it sounds.
        note(0.0, 40.0, 48, 80),
        note(0.0, 40.0, 55, 81),
        note(17.0, 2.0, 64, 82),
        // Played by hand: not on any row.
        note(41.037, 0.711, 60, 70),
        note(42.49, 1.3, 62, 71),
        // One key struck again as it is let go.
        note(44.0, 1.0, 60, 60),
        note(45.0, 1.0, 60, 61),
    ];
    let mut tune = file(vec![track("Keys", 2, &keys)]);
    tune.signatures = vec![(0, (4, 4)), (40 * BEAT_OF_FILE, (3, 4))];
    import(&mut studio, &tune);
    let module = module(&studio, "Keys");
    let places: Vec<(f64, f64)> = blocks(&studio, module).into_iter().map(|(_, from, to)| (from, to)).collect();
    let expected = [(0.0, 16.0), (16.0, 32.0), (32.0, 40.0), (40.0, 52.0)];
    assert_eq!(places, expected, "a note that is held goes on from pattern to pattern");

    let out = export(&mut studio);
    assert_eq!((out.signatures, out.tracks.len()), (tune.signatures, 1));
    assert_eq!(out.tracks[0].name, "Keys");
    assert!(are_the_same(&out.tracks[0].notes, &keys), "{:#?}", out.tracks[0].notes);
}

#[test]
fn a_tune_in_triplets_has_three_rows_to_a_beat() {
    let mut studio = Studio::new();
    let notes: Vec<MidiNote> = (0..24).map(|n| note(n as f64 / 3.0, 1.0 / 3.0, 60 + n, 100)).collect();
    import(&mut studio, &file(vec![track("Run", 0, &notes)]));
    let pattern = studio.app.doc().patterns[0].clone();
    assert_eq!((pattern.rows_per_beat, pattern.rows), (3, 48));
    assert!(pattern.tracks[0].cells.values().all(|cell| cell.delay.is_none()));
}

#[test]
fn a_song_that_has_something_in_it_keeps_its_own_tempo() {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::AddPattern(sine));
    let pattern = studio.app.pattern().unwrap().id;
    studio.run(Action::AddBlock { pattern, start: 0 });
    let mut tune = file(vec![track("Sine", 0, &[note(0.0, 1.0, 60, 100)])]);
    tune.tempos = vec![(0, 90.0)];
    import(&mut studio, &tune);
    assert_eq!(studio.app.doc().tempo, 120.0);
    assert_eq!(blocks(&studio, module(&studio, "Sine 2")).len(), 1, "no two modules have one name");
}

#[test]
fn a_file_that_cannot_be_read_changes_nothing_and_says_why() {
    let mut studio = Studio::new();
    let before = studio.app.doc().clone();
    let path = studio.folder.join("notes.mid");
    std::fs::write(&path, "not a tune").unwrap();
    studio.run(Action::ImportMidi(path.clone()));
    assert_eq!(studio.app.status, "notes.mid was not read: not a MIDI file");
    std::fs::write(&path, file(Vec::new()).write()).unwrap();
    studio.run(Action::ImportMidi(path));
    assert_eq!(studio.app.status, "notes.mid was not read: there are no notes in it");
    assert_eq!(*studio.app.doc(), before);
}

#[test]
fn a_file_whose_song_is_longer_than_a_day_changes_nothing_and_says_why() {
    let mut studio = Studio::new();
    let before = studio.app.doc().clone();
    // A damaged file can have a note a long way after the others.
    let notes = [note(0.0, 1.0, 36, 100), note(200_000.0, 1.0, 36, 100)];
    import(&mut studio, &file(vec![track("Bass", 0, &notes)]));
    assert_eq!(studio.app.status, "tune.mid was not read: the song in it is longer than 172800 beats");
    assert_eq!(*studio.app.doc(), before);

    // A tempo that is set a long way after the last note is as much a part of the song.
    let mut tune = file(vec![track("Bass", 0, &notes[..1])]);
    tune.tempos = vec![(0, 120.0), (200_000 * BEAT_OF_FILE, 90.0)];
    import(&mut studio, &tune);
    assert_eq!(studio.app.status, "tune.mid was not read: the song in it is longer than 172800 beats");
    assert_eq!(*studio.app.doc(), before);
}

/// A song of 16 beats with notes on rows 0 and 1 of its pattern. Returns the module.
fn two_notes(studio: &mut Studio, kind: &str) -> Id {
    let module = studio.add_wired(kind);
    play_two_notes(studio, module);
    module
}

fn play_two_notes(studio: &mut Studio, module: Id) {
    studio.run(Action::AddPattern(module));
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.run(Action::EnterNote(0));
    studio.run(Action::EnterNote(0));
    let pattern = studio.app.pattern().unwrap().id;
    studio.run(Action::AddBlock { pattern, start: 0 });
    studio.run(Action::ShowTab(Tab::Modules));
}

#[test]
fn what_an_arpeggiator_makes_of_the_notes_is_what_the_module_plays() {
    let mut studio = Studio::new();
    let synth = studio.add_wired("noot.synth");
    studio.run(Action::AddArpeggiatorFor { module: synth });
    let Selected::Module(arpeggiator) = studio.app.view.selected else { panic!("{}", studio.app.status) };
    play_two_notes(&mut studio, arpeggiator);
    let run = export(&mut studio);
    assert_eq!((run.tracks.len(), run.tracks[0].name.as_str()), (1, "Simple synth"));
    assert!(run.tracks[0].notes.len() > 8, "{} notes", run.tracks[0].notes.len());
}

#[test]
fn the_notes_are_written_as_they_are_heard() {
    let mut studio = Studio::new();
    let synth = two_notes(&mut studio, "noot.synth");
    studio.run(Action::SetTempo { tempo: 90.0, done: true });
    let straight = export(&mut studio);
    assert!((straight.tempos[0].1 - 90.0).abs() < 0.001);
    let starts = |file: &MidiFile| file.tracks[0].notes.iter().map(|note| note.start).collect::<Vec<u64>>();
    let first = starts(&straight);
    assert_eq!(first.len(), 2);

    // With swing the second row comes late: by half a row, which is an eighth of a beat.
    studio.run(Action::SetSongSwing(25));
    let swung = starts(&export(&mut studio));
    assert_eq!((swung[0], swung[1] - first[1]), (first[0], BEAT_OF_FILE / 8));

    // What an arpeggiator makes of the notes is what the module plays.
    // What is muted is not heard.
    studio.run(Action::Toggle(synth, Flag::Mute));
    let path = studio.folder.join("silent.mid");
    studio.run(Action::ExportMidi(path));
    studio.app.wait();
    assert_eq!(studio.app.status, "Wrote silent.mid: 0 tracks, 0 notes");
}

#[test]
fn a_file_is_chosen_from_the_list_and_gets_its_ending() {
    let mut studio = Studio::new();
    two_notes(&mut studio, "noot.drums");
    let folder: PathBuf = studio.folder.clone();
    std::fs::write(folder.join("song.MID"), "").unwrap();
    std::fs::write(folder.join("song.txt"), "").unwrap();
    studio.run(Action::Browse(Purpose::ImportMidi));
    studio.run(Action::PickerGo(folder.clone()));
    let listed = |studio: &Studio| -> Vec<String> {
        let entries = &studio.app.picker.as_ref().unwrap().entries;
        entries.iter().filter(|e| !e.folder).map(|e| e.name.clone()).collect()
    };
    assert_eq!(listed(&studio), ["song.MID"]);

    studio.run(Action::Browse(Purpose::ExportMidi));
    studio.run(Action::PickerChoose(folder.join("tune")));
    studio.app.wait();
    let written = MidiFile::read(&std::fs::read(Path::new(&folder).join("tune.mid")).unwrap()).unwrap();
    assert_eq!(written.tracks[0].channel, 9, "a drum synth is on the channel of the drums");
    studio.run(Action::Browse(Purpose::ExportMidi));
    studio.run(Action::PickerChoose(folder.join("tune.mid")));
    assert_eq!(studio.app.dialog.as_ref().unwrap().title, "tune.mid is already there");
}
