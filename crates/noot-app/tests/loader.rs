//! The sample loader: a file is chosen and heard before it is loaded. Folders are kept as
//! bookmarks, the files that were loaded last are at hand, and a tracker file is a folder of
//! its samples.

mod common;
#[path = "../../noot-storage/tests/common/sound_font.rs"]
mod sound_font;
#[path = "../../noot-storage/tests/common/tracker.rs"]
mod tracker_files;
#[path = "../../noot-storage/tests/common/zip_file.rs"]
mod zip_file;

use common::*;
use noot_app::{Action, Audition, Purpose, SF2_PLAYER};
use noot_doc::{Id, SampleRef};
use std::path::{Path, PathBuf};
use tracker_files::Given;

/// A Sample player, and the loader open for its first slot in a folder `samples` of the
/// session. In the folder: `kick.wav` at level 0.5, `snare.wav` at level 0.25, and a folder
/// `toms` with `tom.wav` at level 0.125. Each sound is a tenth of a second long.
fn loading() -> (Studio, Id, PathBuf) {
    let mut studio = Studio::new();
    let kit = studio.add("noot.sampler");
    let samples = studio.folder.join("samples");
    std::fs::create_dir_all(samples.join("toms")).unwrap();
    for (name, level) in [("kick.wav", 0.5), ("snare.wav", 0.25), ("toms/tom.wav", 0.125)] {
        std::fs::rename(studio.wav("new.wav", level, RATE / 10), samples.join(name)).unwrap();
    }
    studio.run(Action::Browse(Purpose::Sample { module: kit, slot: 0 }));
    studio.run(Action::PickerGo(samples.clone()));
    (studio, kit, samples)
}

/// Each name in the folder that the loader shows, with true for a folder.
fn listed(studio: &Studio) -> Vec<(String, bool)> {
    let picker = studio.app.picker.clone().unwrap();
    picker.entries.into_iter().map(|entry| (entry.name, entry.folder)).collect()
}

fn chosen(studio: &Studio) -> Option<PathBuf> {
    studio.app.picker.as_ref().unwrap().chosen.clone()
}

/// The names of the files that the loader lists as loaded last.
fn lately(studio: &Studio) -> Vec<String> {
    let name = |file: &PathBuf| file.file_name().unwrap().to_string_lossy().into_owned();
    studio.app.picker.as_ref().unwrap().recent.iter().map(name).collect()
}

fn slot(studio: &Studio, module: Id, slot: usize) -> Option<SampleRef> {
    studio.app.doc().module(module).unwrap().samples[slot].clone()
}

/// Loads a file into the first slot of a module through the loader, and opens the loader again.
fn load(studio: &mut Studio, module: Id, file: &Path) {
    studio.run(Action::Browse(Purpose::Sample { module, slot: 0 }));
    studio.run(Action::PickerChoose(file.into()));
    studio.app.wait();
    studio.run(Action::Browse(Purpose::Sample { module, slot: 0 }));
}

/// A sound that rises by 100 steps of 16 bits a frame. Frame 150 is at 15000 of 32768.
fn ramp(frames: usize) -> Vec<i16> {
    (0..frames).map(|frame| frame as i16 * 100).collect()
}

fn level(steps: i32) -> f32 {
    steps as f32 / 32768.0
}

/// A wav file of one channel and 16 bits, at the rate of the sound card.
fn wav_of(path: &Path, sound: &[i16]) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE as u32,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut wav = hound::WavWriter::create(path, spec).unwrap();
    sound.iter().for_each(|value| wav.write_sample(*value).unwrap());
    wav.finalize().unwrap();
}

// ---- Choosing and hearing

#[test]
fn a_file_is_chosen_and_heard_before_it_is_loaded() {
    let (mut studio, kit, samples) = loading();
    assert_eq!(listed(&studio), [("toms".into(), true), ("kick.wav".into(), false), ("snare.wav".into(), false)]);
    assert_eq!(chosen(&studio), None);

    let kick = samples.join("kick.wav");
    studio.run(Action::LoaderChoose(kick.clone()));
    studio.app.wait();
    assert_eq!(chosen(&studio), Some(kick.clone()));
    assert_eq!(studio.sound(256)[100], 0.5, "it plays");
    assert_eq!(studio.app.auditioning(), Some((&Audition::File(kick.clone()), 256)));
    assert_eq!(slot(&studio, kit, 0), None, "and nothing is loaded");
    let heard = studio.app.heard_in_loader().expect("the loader shows its wave and its length");
    assert_eq!((heard.sound.frames(), heard.round), (RATE / 10, None));

    // Another file takes its place.
    studio.run(Action::LoaderChoose(samples.join("snare.wav")));
    studio.app.wait();
    assert_eq!(studio.sound(256)[100], 0.25);

    // Enter, or the button "Load", loads the chosen file. The loader closes, and the sound stops.
    studio.run(Action::LoaderEnter);
    studio.app.wait();
    assert_eq!(slot(&studio, kit, 0).map(|sample| sample.name), Some("snare.wav".into()));
    assert!(studio.app.picker.is_none());
    let sound = studio.sound(1024);
    assert!(sound[0] > 0.2 && sound[600] == 0.0, "it fades away");
}

#[test]
fn space_plays_the_chosen_file_and_stops_it() {
    let (mut studio, _, samples) = loading();
    studio.run(Action::LoaderPlay);
    assert_eq!(studio.app.auditioning(), None, "nothing is chosen");

    let kick = samples.join("kick.wav");
    studio.run(Action::LoaderChoose(kick.clone()));
    studio.app.wait();
    studio.sound(256);
    studio.run(Action::LoaderPlay);
    assert_eq!(studio.app.auditioning(), None, "it was playing, so it stops");
    studio.sound(1024);
    studio.run(Action::LoaderPlay);
    assert_eq!(studio.sound(256)[100], 0.5, "and it plays again, from its start");
}

#[test]
fn with_play_when_chosen_off_a_chosen_file_is_shown_and_is_silent() {
    let (mut studio, _, samples) = loading();
    studio.run(Action::SetPlayWhenChosen(false));
    studio.run(Action::LoaderChoose(samples.join("kick.wav")));
    studio.app.wait();
    assert_eq!(peak(&studio.sound(256)), 0.0);
    assert!(studio.app.heard_in_loader().is_some(), "its wave is there");
    studio.run(Action::LoaderPlay);
    assert_eq!(studio.sound(256)[100], 0.5, "Space plays it");

    // The switch is kept for the next session.
    let next = Studio::in_folder(studio.folder.clone());
    assert!(next.app.settings().no_play_when_chosen);
}

#[test]
fn the_arrow_keys_go_through_the_list_and_enter_opens_a_folder() {
    let (mut studio, _, samples) = loading();
    studio.run(Action::LoaderStep(1));
    assert_eq!(chosen(&studio), Some(samples.join("toms")), "down, with nothing chosen, takes the first");
    studio.run(Action::LoaderStep(1));
    studio.app.wait();
    assert_eq!(chosen(&studio), Some(samples.join("kick.wav")));
    assert_eq!(studio.sound(256)[100], 0.5, "a file that is reached by a key plays");
    studio.run(Action::LoaderStep(5));
    assert_eq!(chosen(&studio), Some(samples.join("snare.wav")), "the list ends there");
    studio.run(Action::LoaderStep(-2));
    assert_eq!(chosen(&studio), Some(samples.join("toms")));
    assert_eq!(studio.app.auditioning(), None, "a folder is silent");

    studio.run(Action::LoaderEnter);
    assert_eq!(studio.app.picker.as_ref().unwrap().folder, samples.join("toms"));
    assert_eq!((listed(&studio), chosen(&studio)), (vec![("tom.wav".into(), false)], None));
    studio.run(Action::LoaderStep(-1));
    assert_eq!(chosen(&studio), Some(samples.join("toms/tom.wav")), "up, with nothing chosen, takes the last");
}

#[test]
fn the_sound_stops_when_the_loader_goes_to_another_folder_or_closes() {
    let (mut studio, _, samples) = loading();
    studio.run(Action::LoaderChoose(samples.join("kick.wav")));
    studio.app.wait();
    studio.sound(256);
    studio.run(Action::PickerGo(samples.join("toms")));
    assert_eq!(studio.app.auditioning(), None);

    studio.run(Action::LoaderChoose(samples.join("toms/tom.wav")));
    studio.app.wait();
    studio.sound(256);
    studio.run(Action::ClosePicker);
    assert_eq!(studio.app.auditioning(), None);
    assert!(studio.app.picker.is_none());
}

#[test]
fn a_file_that_cannot_be_played_says_so_in_the_loader() {
    let (mut studio, _, samples) = loading();
    let broken = samples.join("broken.wav");
    std::fs::write(&broken, b"no sound in here").unwrap();
    studio.run(Action::LoaderChoose(broken));
    studio.app.wait();
    let problem = studio.app.picker.as_ref().unwrap().problem.clone();
    assert!(problem.starts_with("broken.wav cannot be played: "), "{problem}");
    // The line goes when another file is chosen.
    studio.run(Action::LoaderChoose(samples.join("kick.wav")));
    assert_eq!(studio.app.picker.as_ref().unwrap().problem, "");
}

// ---- The note keys

#[test]
fn a_note_key_plays_the_chosen_file_at_the_pitch_of_the_key() {
    let (mut studio, _, samples) = loading();
    let rise = samples.join("rise.wav");
    wav_of(&rise, &ramp(300));
    studio.run(Action::SetPlayWhenChosen(false));
    studio.run(Action::LoaderChoose(rise));
    studio.app.wait();

    // The Z key at octave 4 is the root note of a new Sample player: the sample as it was recorded.
    studio.run(Action::LoaderNote(0));
    let sound = studio.sound(512);
    assert_eq!((sound[150], sound[299], sound[300]), (level(15000), level(29900), 0.0));

    // The Q key is an octave above the Z key: twice as fast.
    studio.run(Action::LoaderNote(12));
    let sound = studio.sound(512);
    assert!((sound[75] - level(15000)).abs() < 1e-4 && sound[150] == 0.0, "{}", sound[75]);

    // An octave down in the pattern editor is an octave down here: half as fast.
    studio.run(Action::ChangeOctave(-1));
    studio.run(Action::LoaderNote(0));
    let sound = studio.sound(1024);
    assert!((sound[300] - level(15000)).abs() < 1e-4 && sound[598] > 0.0 && sound[600] == 0.0);

    // A sample with no loop plays to its end after the key has gone up.
    studio.run(Action::LoaderNote(12));
    studio.run(Action::LoaderNoteOff);
    assert!(studio.sound(512)[290] > 0.8);
}

#[test]
fn a_sample_with_a_loop_goes_round_it_for_as_long_as_the_note_key_is_down() {
    let (mut studio, _, samples) = loading();
    let tone = Given { wide: true, rate: RATE as u32, round: Some((100, 200)), ..Given::new("tone", &ramp(300)) };
    std::fs::write(samples.join("tune.s3m"), tracker_files::s3m_file("Tune", &[tone])).unwrap();
    let sample = samples.join("tune.s3m/01 tone");
    studio.run(Action::SetPlayWhenChosen(false));
    studio.run(Action::LoaderChoose(sample.clone()));
    studio.app.wait();
    assert_eq!(studio.app.heard_in_loader().unwrap().round, Some((100, 200, false)), "the loader shows the loop");

    studio.run(Action::LoaderNote(0));
    let sound = studio.sound(1000);
    assert_eq!((sound[199], sound[200], sound[999]), (level(19900), level(10000), level(19900)), "round and round");
    studio.run(Action::LoaderNoteOff);
    let sound = studio.sound(1000);
    assert!(sound[0] > 0.0 && sound[600] == 0.0, "the key is up: it fades away");
    assert_eq!(studio.app.auditioning(), None);

    // Space plays it once, from its start to its end.
    studio.run(Action::LoaderPlay);
    let sound = studio.sound(1000);
    assert_eq!((sound[250], sound[299], sound[300]), (level(25000), level(29900), 0.0));
}

#[test]
fn a_key_that_goes_up_before_the_file_is_read_plays_the_sample_once() {
    let (mut studio, _, samples) = loading();
    let tone = Given { wide: true, rate: RATE as u32, round: Some((100, 200)), ..Given::new("tone", &ramp(300)) };
    std::fs::write(samples.join("tune.s3m"), tracker_files::s3m_file("Tune", &[tone])).unwrap();
    studio.run(Action::PickerGo(samples.join("tune.s3m")));
    studio.run(Action::SetPlayWhenChosen(false));
    studio.run(Action::LoaderStep(1));
    studio.run(Action::LoaderNote(0));
    studio.run(Action::LoaderNoteOff);
    studio.app.wait();
    let sound = studio.sound(1000);
    assert_eq!((sound[250], sound[300]), (level(25000), 0.0), "to its end, and not round its loop");
}

// ---- Tracker files

/// `tune.xm` in a folder: an instrument "Lead" with a sample "bass" that has a loop that goes
/// back and forth, and a sample with no name.
fn a_tune(folder: &Path) -> PathBuf {
    let bass = Given { wide: true, round: Some((40, 160)), back_and_forth: true, ..Given::new("bass", &ramp(200)) };
    let other = Given::new("", &ramp(50));
    let file = folder.join("tune.xm");
    std::fs::write(&file, tracker_files::xm_file("A tune", &[("Lead", &[bass, other])], (0, 0))).unwrap();
    file
}

#[test]
fn a_tracker_file_is_a_folder_of_its_samples_and_a_sample_comes_with_its_loop() {
    let (mut studio, kit, samples) = loading();
    let tune = a_tune(&samples);
    studio.run(Action::PickerGo(samples.clone()));
    assert!(listed(&studio).contains(&("tune.xm".into(), true)), "{:?}", listed(&studio));

    studio.run(Action::PickerGo(tune.clone()));
    // A sample with no name has the name of its instrument.
    assert_eq!(listed(&studio), [("01 bass".into(), false), ("02 Lead".into(), false)]);

    studio.run(Action::PickerChoose(tune.join("01 bass")));
    studio.app.wait();
    let loaded = slot(&studio, kit, 0).unwrap();
    assert_eq!((loaded.name.as_str(), loaded.loop_points, loaded.back_and_forth), ("01 bass", Some((40, 160)), true));
    let sound = studio.app.sample(kit, 0).unwrap();
    assert_eq!((sound.frames(), sound.rate, sound.bits), (200, 8363.0, 16), "in tune at the root note");
    assert_eq!(sound.data[150], level(15000));
    assert_eq!(
        studio.app.status, "Loaded 01 bass. It has a loop: the switch \"loop\" of the module plays it",
        "the Sample player goes round a loop only with its switch on"
    );
    assert_eq!(studio.app.undo_label(), Some("Load 01 bass into Sample player"));

    // The loader opens in the tracker file the next time.
    studio.run(Action::Browse(Purpose::Sample { module: kit, slot: 1 }));
    assert_eq!(studio.app.picker.as_ref().unwrap().folder, tune);
    assert_eq!(lately(&studio), ["01 bass"]);
    // The project keeps the sample as a wav file, with its loop.
    let file = studio.folder.join("song.noot");
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();
    let mut next = Studio::in_folder(studio.folder.clone());
    next.run(Action::Open(file));
    next.app.wait();
    assert_eq!(slot(&next, kit, 0), Some(loaded));
}

#[test]
fn a_tracker_file_in_a_zip_file_is_a_folder_too() {
    let (mut studio, kit, samples) = loading();
    let tune = std::fs::read(a_tune(&samples)).unwrap();
    let pack = samples.join("pack.zip");
    std::fs::write(&pack, zip_file::zip(&[(b"Songs/tune.xm".to_vec(), tune)])).unwrap();
    studio.run(Action::PickerGo(pack.join("Songs")));
    assert_eq!(listed(&studio), [("tune.xm".into(), true)]);
    studio.run(Action::PickerGo(pack.join("Songs/tune.xm")));
    assert_eq!(listed(&studio), [("01 bass".into(), false), ("02 Lead".into(), false)]);
    studio.run(Action::PickerChoose(pack.join("Songs/tune.xm/02 Lead")));
    studio.app.wait();
    assert_eq!(slot(&studio, kit, 0).map(|sample| (sample.name, sample.loop_points)), Some(("02 Lead".into(), None)));
}

#[test]
fn a_file_that_only_has_the_name_of_a_tracker_file_says_what_is_wrong() {
    let (mut studio, _, samples) = loading();
    std::fs::write(samples.join("go.mod"), b"module example\n").unwrap();
    studio.run(Action::PickerGo(samples.join("go.mod")));
    let picker = studio.app.picker.as_ref().unwrap();
    assert_eq!(picker.problem, "go.mod is not a tracker file that is read");
    assert_eq!(picker.folder, samples, "the list stays where it was");
}

#[test]
fn a_tracker_file_is_a_folder_only_where_a_sample_is_loaded() {
    let (mut studio, _, samples) = loading();
    a_tune(&samples);
    std::fs::write(samples.join("song.noot"), b"").unwrap();
    studio.run(Action::ClosePicker);
    studio.run(Action::Browse(Purpose::Open));
    studio.run(Action::PickerGo(samples.clone()));
    assert_eq!(listed(&studio), [("toms".into(), true), ("song.noot".into(), false)]);

    // An SF2 player loads SoundFont files, and those are not in a tracker file.
    studio.run(Action::ClosePicker);
    let player = studio.add(SF2_PLAYER);
    studio.run(Action::Browse(Purpose::Sample { module: player, slot: 0 }));
    studio.run(Action::PickerGo(samples));
    assert_eq!(listed(&studio), [("toms".into(), true)]);
}

// ---- Bookmarks

#[test]
fn a_folder_is_kept_as_a_bookmark_and_let_go_with_the_same_button() {
    let (mut studio, kit, samples) = loading();
    studio.run(Action::ToggleBookmark);
    studio.run(Action::PickerGo(samples.join("toms")));
    studio.run(Action::ToggleBookmark);
    assert_eq!(studio.app.settings().bookmarks, [samples.clone(), samples.join("toms")]);

    // They are kept with the settings of the program: another session, and any project, has them.
    let mut next = Studio::in_folder(studio.folder.clone());
    assert_eq!(next.app.settings().bookmarks, [samples.clone(), samples.join("toms")]);
    next.run(Action::Browse(Purpose::Sample { module: kit, slot: 0 }));
    next.run(Action::PickerGo(samples.clone()));
    next.run(Action::ToggleBookmark);
    assert_eq!(next.app.settings().bookmarks, [samples.join("toms")], "in a folder that is kept, the button lets go");
}

#[test]
fn a_tracker_file_and_a_folder_of_a_zip_file_can_be_bookmarks() {
    let (mut studio, _, samples) = loading();
    let tune = a_tune(&samples);
    studio.run(Action::PickerGo(tune.clone()));
    studio.run(Action::ToggleBookmark);
    studio.run(Action::PickerGo(samples.clone()));
    studio.run(Action::PickerGo(studio.app.settings().bookmarks[0].clone()));
    assert_eq!(listed(&studio), [("01 bass".into(), false), ("02 Lead".into(), false)]);
}

// ---- The samples that were loaded last

#[test]
fn the_files_that_were_loaded_last_are_listed_with_the_newest_first() {
    let (mut studio, kit, samples) = loading();
    assert_eq!(lately(&studio), [] as [&str; 0]);
    load(&mut studio, kit, &samples.join("kick.wav"));
    load(&mut studio, kit, &samples.join("snare.wav"));
    assert_eq!(lately(&studio), ["snare.wav", "kick.wav"]);
    load(&mut studio, kit, &samples.join("kick.wav"));
    assert_eq!(lately(&studio), ["kick.wav", "snare.wav"], "a file is listed once");

    // A file that is loaded to the bench of the sample editor is one of them.
    studio.run(Action::LoadToBench(samples.join("toms/tom.wav")));
    studio.app.wait();
    studio.run(Action::Browse(Purpose::Bench));
    assert_eq!(lately(&studio), ["tom.wav", "kick.wav", "snare.wav"]);

    // A click on one of them chooses it and plays it, from any folder.
    studio.run(Action::PickerGo(samples.join("toms")));
    studio.run(Action::LoaderChoose(samples.join("snare.wav")));
    studio.app.wait();
    assert_eq!(studio.sound(256)[100], 0.25);

    // A file that is gone is not listed. The next session has the list.
    std::fs::remove_file(samples.join("kick.wav")).unwrap();
    let mut next = Studio::in_folder(studio.folder.clone());
    next.run(Action::Browse(Purpose::Bench));
    assert_eq!(lately(&next), ["tom.wav", "snare.wav"]);
}

#[test]
fn the_list_of_files_loaded_last_holds_twelve_and_only_what_was_loaded() {
    let (mut studio, kit, samples) = loading();
    for n in 1..=13 {
        let file = samples.join(format!("hit {n:02}.wav"));
        std::fs::copy(samples.join("kick.wav"), &file).unwrap();
        load(&mut studio, kit, &file);
    }
    let listed = lately(&studio);
    assert_eq!((listed.len(), listed[0].as_str(), listed[11].as_str()), (12, "hit 13.wav", "hit 02.wav"));

    // A file that could not be loaded is not one of them.
    let broken = samples.join("broken.wav");
    std::fs::write(&broken, b"no sound in here").unwrap();
    load(&mut studio, kit, &broken);
    assert_eq!(lately(&studio)[0], "hit 13.wav");
}

#[test]
fn the_list_of_files_loaded_last_shows_only_what_the_slot_can_take() {
    let (mut studio, kit, samples) = loading();
    let font = samples.join("piano.sf2");
    std::fs::write(&font, sound_font::tiny().bytes()).unwrap();
    let player = studio.add(SF2_PLAYER);
    load(&mut studio, kit, &samples.join("kick.wav"));
    load(&mut studio, player, &font);
    assert_eq!(lately(&studio), ["piano.sf2"], "an SF2 player loads SoundFont files");
    studio.run(Action::Browse(Purpose::Sample { module: kit, slot: 0 }));
    assert_eq!(lately(&studio), ["kick.wav"], "and a Sample player loads sound files");
}
