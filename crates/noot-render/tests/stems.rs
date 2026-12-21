//! A song rendered as one file for each module or group that makes a sound.

use noot_core::TICKS_PER_BEAT as BEAT;
use noot_doc::{Cell, Document, Edit, Id, LinkKind, Note};
use noot_modules::{MODULES, compressor, delay, follower, reverb, synth};
use noot_render::{Depth, Error, Format, Settings, Tail, finish, pass, render_stems, stems};
use std::path::{Path, PathBuf};

const RATE: u32 = 48_000;

fn add(edit: &mut Edit, kind: &str, name: &str) -> Id {
    let table = MODULES.iter().find(|table| table.descriptor.id.as_str() == kind).unwrap();
    let params = table.descriptor.params.as_slice().iter().map(|p| p.default).collect();
    edit.add_module(kind, name, params, 0, [0.0; 2])
}

/// A synth with a pattern of four beats and a block for it: a note on each of these rows,
/// which are half beats. A note with a chance plays that many times in a hundred.
fn part(edit: &mut Edit, name: &str, step: i32, rows: &[(u32, Option<u8>)]) -> Id {
    let id = add(edit, "noot.synth", name);
    let short = |m: &mut noot_doc::Module| (m.params[synth::SUSTAIN], m.params[synth::RELEASE]) = (0.6, 50.0);
    edit.change_module(id, short).unwrap();
    let pattern = edit.add_pattern(id, name, 8, 2, 1).unwrap();
    let note = |chance| Cell { note: Note::On(step), chance, ..Cell::default() };
    let cells = rows.iter().map(|(row, chance)| (*row, note(*chance)));
    edit.set_cells(pattern, 0, cells.collect()).unwrap();
    edit.add_block(pattern, 0, 4 * BEAT).unwrap();
    id
}

const KICK: [(u32, Option<u8>); 4] = [(0, None), (2, None), (4, None), (6, None)];

/// A kick, a bass and a lead, each wired to the output and to one reverb.
fn band() -> (Edit, [Id; 4], Id) {
    let mut edit = Edit::new(&Document::new("Band"));
    let out = add(&mut edit, "noot.out", "Main out");
    let kick = part(&mut edit, "Kick", 36, &KICK);
    let bass = part(&mut edit, "Bass", 40, &[(0, None), (1, Some(50)), (3, Some(50)), (5, Some(50)), (7, Some(50))]);
    let lead = part(&mut edit, "Lead", 64, &[(0, None), (2, Some(50)), (3, Some(50)), (6, Some(50))]);
    let room = add(&mut edit, "noot.reverb", "Room");
    edit.change_module(room, |m| m.params[reverb::MIX] = 1.0).unwrap();
    for id in [kick, bass, lead] {
        edit.add_link(LinkKind::Audio, (id, 0), (out, 0)).unwrap();
        edit.add_link(LinkKind::Audio, (id, 0), (room, 0)).unwrap();
    }
    edit.add_link(LinkKind::Audio, (room, 0), (out, 0)).unwrap();
    (edit, [kick, bass, lead, room], out)
}

/// The song as 32 bit wav files with half a second of tail, and nothing done to it.
fn plain() -> Settings {
    Settings {
        range: (0, 4 * BEAT),
        rate: RATE,
        tail: Some(Tail { seconds: 0.5, fade: false }),
        trim: false,
        seamless: false,
        normalise: false,
        format: Format::Wav,
        depth: Depth::Float32,
        dither: false,
    }
}

fn folder(name: &str) -> PathBuf {
    let folder =
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("noot-stems-{}", std::process::id())).join(name);
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

fn the_whole_song(doc: &Document, settings: &Settings) -> Vec<f32> {
    let (mut sound, body) = pass(doc, MODULES, &|_| None, settings, &mut |_| true).unwrap();
    finish(&mut sound, body, settings);
    sound
}

fn read(path: &Path) -> Vec<f32> {
    hound::WavReader::open(path).unwrap().into_samples::<f32>().map(Result::unwrap).collect()
}

/// Renders the stems. Gives the name of each file, and its sound.
fn rendered(doc: &Document, settings: &Settings, to: &str) -> Vec<(String, Vec<f32>)> {
    let folder = folder(to);
    let (files, _) = render_stems(doc, MODULES, &|_| None, settings, &folder, "wav", &|_| true).unwrap();
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), files.len(), "nothing else is left in the folder");
    files.iter().map(|file| (file.file_stem().unwrap().to_string_lossy().into_owned(), read(file))).collect()
}

fn names(files: &[(String, Vec<f32>)]) -> Vec<&str> {
    files.iter().map(|(name, _)| name.as_str()).collect()
}

/// How far the files added together are from the whole song at the worst frame.
fn off(files: &[(String, Vec<f32>)], whole: &[f32]) -> f32 {
    assert!(whole.iter().any(|x| x.abs() > 0.1), "there is something to compare");
    let sum = |n: usize| files.iter().map(|(_, sound)| sound[n]).sum::<f32>();
    (0..whole.len()).map(|n| (sum(n) - whole[n]).abs()).fold(0.0, f32::max)
}

#[test]
fn the_stems_add_up_to_the_song_with_the_effect_they_share_and_the_chances_of_the_mix() {
    let doc = band().0.finish("").0;
    let files = rendered(&doc, &plain(), "add up");
    assert_eq!(names(&files), ["Kick", "Bass", "Lead"], "an effect has no file: its sound is in those it works on");
    assert!(off(&files, &the_whole_song(&doc, &plain())) < 1e-4);
    // Each has its own echo in the room, after the end of the song.
    assert!(files.iter().all(|(_, sound)| sound[4 * 2 * 24_000 + 9_600..].iter().any(|x| x.abs() > 1e-4)));
}

#[test]
fn a_bass_that_ducks_under_the_kick_ducks_in_its_stem_too() {
    let mut edit = Edit::new(&Document::new("Duck"));
    let out = add(&mut edit, "noot.out", "Main out");
    let kick = part(&mut edit, "Kick", 36, &KICK);
    let bass = part(&mut edit, "Bass", 40, &[(0, None)]);
    let duck = add(&mut edit, "noot.compressor", "Duck");
    let hard = |m: &mut noot_doc::Module| {
        (m.params[compressor::THRESHOLD], m.params[compressor::RATIO]) = (-40.0, 20.0);
    };
    edit.change_module(duck, hard).unwrap();
    edit.add_link(LinkKind::Audio, (kick, 0), (out, 0)).unwrap();
    edit.add_link(LinkKind::Audio, (bass, 0), (duck, 0)).unwrap();
    edit.add_link(LinkKind::Audio, (kick, 0), (duck, compressor::KEY)).unwrap();
    edit.add_link(LinkKind::Audio, (duck, 0), (out, 0)).unwrap();
    let doc = edit.finish("").0;
    let files = rendered(&doc, &plain(), "duck");
    assert_eq!(names(&files), ["Kick", "Bass"]);
    assert!(off(&files, &the_whole_song(&doc, &plain())) < 1e-4);

    // With the compressor bypassed the bass is louder.
    let mut edit = Edit::new(&doc);
    edit.change_module(duck, |m| m.bypass = true).unwrap();
    let steady = rendered(&edit.finish("").0, &plain(), "no duck");
    let level = |sound: &[f32]| sound.iter().map(|x| x * x).sum::<f32>();
    assert!(level(&files[1].1) < 0.8 * level(&steady[1].1));
}

#[test]
fn what_follows_another_part_follows_it_in_a_stem_too() {
    let (mut edit, [kick, _, lead, _], _) = band();
    let follower = add(&mut edit, "noot.follower", "Follower");
    edit.change_module(follower, |m| m.params[follower::GAIN] = 12.0).unwrap();
    edit.add_link(LinkKind::Audio, (kick, 0), (follower, 0)).unwrap();
    // With nothing else said, the link moves the cutoff over the whole of its range.
    edit.add_link(LinkKind::Control, (follower, 0), (lead, synth::CUTOFF)).unwrap();
    let doc = edit.finish("").0;
    let files = rendered(&doc, &plain(), "follow");
    assert_eq!(names(&files), ["Kick", "Bass", "Lead"]);
    assert!(off(&files, &the_whole_song(&doc, &plain())) < 1e-4);
}

#[test]
fn a_group_is_one_stem_and_what_is_muted_or_not_soloed_is_in_none() {
    let (mut edit, [kick, bass, lead, _], _) = band();
    edit.add_group("Low/end", &[kick, bass]).unwrap();
    let doc = edit.finish("").0;
    let of = |doc: &Document| {
        let stems = stems(doc, MODULES);
        stems.into_iter().map(|stem| (stem.name, stem.modules)).collect::<Vec<_>>()
    };
    assert_eq!(of(&doc), [("Low-end".to_string(), vec![kick, bass]), ("Lead".to_string(), vec![lead])]);

    let mut edit = Edit::new(&doc);
    edit.change_module(bass, |m| m.mute = true).unwrap();
    let muted = edit.finish("").0;
    assert_eq!(of(&muted), [("Low-end".to_string(), vec![kick]), ("Lead".to_string(), vec![lead])]);

    let mut edit = Edit::new(&doc);
    edit.change_module(lead, |m| m.solo = true).unwrap();
    let solo = edit.finish("").0;
    assert_eq!(of(&solo), [("Lead".to_string(), vec![lead])]);
    assert!(off(&rendered(&solo, &plain(), "solo"), &the_whole_song(&solo, &plain())) < 1e-4);
}

#[test]
fn the_stems_add_up_where_a_group_is_turned_down_moved_aside_soloed_or_bypassed() {
    type Change = fn(&mut noot_doc::Group);
    let cases: [(&str, Change); 4] = [
        ("level", |g| (g.volume, g.pan) = (-4.0, 0.5)),
        ("solo", |g| g.solo = true),
        ("mute", |g| g.mute = true),
        ("bypass", |g| g.bypass = true),
    ];
    for (name, change) in cases {
        let (mut edit, [kick, bass, _, room], _) = band();
        edit.change_module(kick, |m| m.pan = -0.75).unwrap();
        let sources = edit.add_group("Low end", &[kick, bass]).unwrap();
        let effects = edit.add_group("Effects", &[room]).unwrap();
        // A bypass is of use on the group with the effect in it.
        edit.change_group(if name == "bypass" { effects } else { sources }, change).unwrap();
        let doc = edit.finish("").0;
        let files = rendered(&doc, &plain(), &format!("group {name}"));
        let off = off(&files, &the_whole_song(&doc, &plain()));
        assert!(off < 1e-4, "{name}: {off} with {:?}", names(&files));
    }
}

#[test]
fn modules_with_one_name_have_files_of_their_own_and_a_silent_one_has_none() {
    let mut edit = Edit::new(&Document::new("Names"));
    let out = add(&mut edit, "noot.out", "Main out");
    for (step, rows) in [(50, &KICK[..]), (60, &KICK[..]), (70, &[])] {
        let id = part(&mut edit, "Synth", step, rows);
        edit.add_link(LinkKind::Audio, (id, 0), (out, 0)).unwrap();
    }
    let doc = edit.finish("").0;
    assert_eq!(names(&rendered(&doc, &plain(), "names")), ["Synth", "Synth 2"]);
}

#[test]
fn the_stems_are_cut_at_one_point_and_normalised_by_one_amount() {
    let mut edit = Edit::new(&Document::new("Ends"));
    let out = add(&mut edit, "noot.out", "Main out");
    let early = part(&mut edit, "Early", 60, &[(0, None), (1, None)]);
    let cut_off = Cell { note: Note::Off, ..Cell::default() };
    edit.set_cells(edit.doc().patterns[0].id, 0, vec![(2, cut_off)]).unwrap();
    let late = part(&mut edit, "Late", 60, &[(0, None)]);
    edit.set_cells(edit.doc().patterns[1].id, 0, vec![(5, cut_off)]).unwrap();
    edit.add_link(LinkKind::Audio, (early, 0), (out, 0)).unwrap();
    let quieter = edit.add_link(LinkKind::Audio, (late, 0), (out, 0)).unwrap();
    edit.set_link_volume(quieter, -12.0).unwrap();
    let doc = edit.finish("").0;

    let whole = rendered(&doc, &plain(), "as it is");
    let done = rendered(&doc, &Settings { trim: true, normalise: true, ..plain() }, "finished");
    let [(_, early), (_, late)] = &done[..] else { panic!("two stems") };
    assert_eq!(early.len(), late.len());
    let seconds = early.len() as f32 / 2.0 / RATE as f32;
    assert!((1.25..1.6).contains(&seconds), "the last note ends at 1.25 s, and dies away: {seconds}");
    let peak = |sound: &[f32]| sound.iter().fold(0.0f32, |most, x| most.max(x.abs()));
    assert!((peak(early) - 1.0).abs() < 1e-4, "the loudest is at full level");
    let was = peak(&whole[1].1) / peak(&whole[0].1);
    assert!((peak(late) / peak(early) - was).abs() < 1e-3, "and the other as much quieter as it was");
}

#[test]
fn it_can_be_stopped_and_leaves_no_files_then() {
    let doc = band().0.finish("").0;
    let folder = folder("stopped");
    let most = std::sync::Mutex::new(0.0f32);
    let told = |at: f32| {
        let mut most = most.lock().unwrap();
        *most = most.max(at);
        *most < 0.3
    };
    let result = render_stems(&doc, MODULES, &|_| None, &plain(), &folder, "wav", &told);
    assert_eq!(result.unwrap_err(), Error::Stopped);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    assert!(*most.lock().unwrap() < 0.6);
}

#[test]
fn the_tail_of_an_echo_goes_round_into_the_start_of_each_stem_of_a_loop() {
    let (mut edit, [kick, ..], out) = band();
    let echo = add(&mut edit, "noot.delay", "Echo");
    edit.change_module(echo, |m| m.params[delay::MIX] = 1.0).unwrap();
    edit.add_link(LinkKind::Audio, (kick, 0), (echo, 0)).unwrap();
    edit.add_link(LinkKind::Audio, (echo, 0), (out, 0)).unwrap();
    let doc = edit.finish("").0;
    let settings = Settings { seamless: true, trim: true, ..plain() };
    let files = rendered(&doc, &settings, "loop");
    assert!(files.iter().all(|(_, sound)| sound.len() == 2 * 4 * 24_000), "exactly as long as the range");
    assert!(off(&files, &the_whole_song(&doc, &settings)) < 1e-4);
}
