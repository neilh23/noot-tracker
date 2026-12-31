//! Saving, opening, samples, autosave and settings.

mod common;
#[path = "../../noot-storage/tests/common/sound_font.rs"]
mod sound_font;
#[path = "../../noot-storage/tests/common/zip_file.rs"]
mod zip_file;

use common::*;
use noot_app::{
    Action, AudioSettings, CLIP_PLAYER, Cursor, EMPTY, Flag, KeyFor, KeyPicker, NewController, Purpose, SF2_PLAYER,
    SampleEdit, Selected, Tab,
};
use noot_doc::{
    Cell, ChangeTo, Condition, Control, ControllerKind, Curve, Dynamics, Effect, Follow, FollowMode, FollowOn,
    FollowTo, Gate, KeyZone, Line, Link, LinkKind, MidiTarget, Note, ParamRef, Pattern, Plays, Progression, Timing,
    Way, over,
};
use noot_modules::{bars, clip, delay, effects_loop, lfo, reverb, slicer, synth};
use noot_storage::FORMAT;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A sample player wired to the output with a sample in its first slot and a pattern that plays it.
fn with_a_sample() -> (Studio, u64) {
    let mut studio = Studio::new();
    let kit = studio.add_wired("noot.sampler");
    let kick = studio.wav("kick.wav", 0.5, 2400);
    studio.run(Action::LoadSample { module: kit, slot: 0, path: kick });
    assert!(studio.app.loading());
    studio.app.wait();
    studio.run(Action::AddPattern(kit));
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.run(Action::EnterNote(0));
    (studio, kit)
}

fn plays_the_sample(studio: &mut Studio) -> bool {
    studio.settle();
    studio.run(Action::Play);
    let sound = studio.sound(BEAT);
    studio.run(Action::Stop);
    sound[200].abs() > 0.1
}

#[test]
fn a_sample_is_loaded_into_a_slot_in_the_background_and_then_plays() {
    let (mut studio, kit) = with_a_sample();
    let slot = studio.app.doc().module(kit).unwrap().samples[0].clone().unwrap();
    assert_eq!((slot.name.as_str(), slot.hash.len()), ("kick.wav", 64));
    assert!(plays_the_sample(&mut studio));

    studio.run(Action::ClearSample { module: kit, slot: 0 });
    assert_eq!(studio.app.status, "Empty slot 1 of Sample player");
    assert!(!plays_the_sample(&mut studio));
    studio.keys(&["Ctrl+Z"]);
    assert!(plays_the_sample(&mut studio), "undo brings the sample back");
}

#[test]
fn a_file_that_is_not_sound_is_refused_and_nothing_changes() {
    let mut studio = Studio::new();
    let kit = studio.add("noot.sampler");
    let notes = studio.folder.join("notes.wav");
    std::fs::write(&notes, "not sound at all").unwrap();
    studio.run(Action::LoadSample { module: kit, slot: 0, path: notes });
    studio.app.wait();
    assert!(
        studio.app.status.starts_with("notes.wav was not loaded: not a wav file it can read"),
        "{}",
        studio.app.status
    );
    assert_eq!(studio.app.doc().module(kit).unwrap().samples[0], None);
}

#[test]
fn a_project_is_saved_closed_and_opened_again_with_its_samples() {
    let (mut studio, _) = with_a_sample();
    let file = studio.folder.join("Low Tide.noot");
    assert!(studio.app.dirty());
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();
    assert_eq!((studio.app.name().as_str(), studio.app.dirty()), ("Low Tide", false));
    assert_eq!(studio.app.status, "Saved Low Tide");
    let saved = studio.app.doc().clone();

    studio.start_empty();
    assert_eq!((studio.app.doc().modules.len(), studio.app.name().as_str()), (1, "Untitled"));

    studio.run(Action::Open(file.clone()));
    studio.app.wait();
    assert_eq!(studio.app.doc(), &saved);
    assert_eq!(studio.app.file(), Some(file.as_path()));
    assert!(!studio.app.dirty());
    studio.run(Action::ShowTab(Tab::Pattern));
    assert!(plays_the_sample(&mut studio));
}

/// A project with three edits: a synth added, renamed to Lead, and the tempo set to 90.
fn three_edits() -> Studio {
    let mut studio = Studio::new();
    let synth = studio.add("noot.synth");
    studio.run(Action::RenameModule { id: synth, name: "Lead".into() });
    studio.run(Action::SetTempo { tempo: 90.0, done: true });
    studio
}

/// Saves, starts a new project and opens the saved one again: what closing the program and
/// coming back does to a project.
fn save_and_come_back(studio: &mut Studio, file: &Path) {
    studio.run(Action::SaveAs(file.into()));
    studio.app.wait();
    studio.start_empty();
    studio.run(Action::Open(file.into()));
    studio.app.wait();
}

/// Undoes until there is nothing left to undo, and gives back what each step was called.
fn undo_everything(studio: &mut Studio) -> Vec<String> {
    let mut undone = Vec::new();
    while let Some(label) = studio.app.undo_label().map(String::from) {
        undone.push(label);
        studio.run(Action::Undo);
    }
    undone
}

#[test]
fn the_history_is_saved_with_the_project_so_undo_reaches_back_past_closing_it() {
    let mut studio = three_edits();
    let file = studio.folder.join("Song.noot");
    save_and_come_back(&mut studio, &file);
    assert!(!studio.app.dirty());

    studio.run(Action::Undo);
    assert_eq!(studio.app.doc().tempo, 120.0, "the last edit before the project was closed");
    assert!(studio.app.dirty());
    studio.run(Action::Redo);
    assert_eq!(studio.app.doc().tempo, 90.0);

    let undone = undo_everything(&mut studio);
    assert_eq!(undone, ["Change tempo", "Rename Simple synth to Lead", "Add Simple synth"]);
    assert_eq!(studio.app.doc().modules.len(), 1, "back to the empty project it began as");
}

#[test]
fn steps_that_were_undone_before_a_save_are_not_in_the_saved_history() {
    let mut studio = three_edits();
    let file = studio.folder.join("Song.noot");
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();

    // The tempo and the name are taken back, and something else is done in their place.
    studio.keys(&["Ctrl+Z", "Ctrl+Z"]);
    studio.add("noot.sampler");
    save_and_come_back(&mut studio, &file);

    assert_eq!(studio.app.doc().modules.len(), 3);
    assert_eq!(undo_everything(&mut studio), ["Add Sample player", "Add Simple synth"]);
}

#[test]
fn a_drag_that_went_on_after_a_save_is_saved_whole_the_next_time() {
    let mut studio = Studio::new();
    let file = studio.folder.join("Song.noot");
    studio.run(Action::SetTempo { tempo: 100.0, done: false });
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();
    studio.run(Action::SetTempo { tempo: 140.0, done: true });
    save_and_come_back(&mut studio, &file);

    assert_eq!(studio.app.doc().tempo, 140.0);
    studio.run(Action::Undo);
    assert_eq!(studio.app.doc().tempo, 120.0, "the whole drag is one step, as it was before the project was closed");
}

#[test]
fn history_that_cannot_be_read_is_left_out_and_the_project_still_opens() {
    let mut studio = three_edits();
    let file = studio.folder.join("Song.noot");
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();
    // The middle step of the three is spoiled in the file.
    let saved = noot_storage::history(&file);
    let spoiled = [saved[0].clone(), "not a step".to_string(), saved[2].clone()];
    let document = noot_storage::open(&file).unwrap().document;
    let steps = noot_storage::Steps { kept: 0, new: &spoiled };
    let parts = noot_storage::Parts { history: Some(steps), ..Default::default() };
    noot_storage::save_with(&file, &document, parts).unwrap();

    studio.start_empty();
    studio.run(Action::Open(file.clone()));
    studio.app.wait();
    assert_eq!(studio.app.dialog, None);
    assert_eq!(studio.app.doc().tempo, 90.0, "the project is all there");
    assert_eq!(studio.app.status, "Some of the history in this project cannot be used. Undo goes back less far");
    assert_eq!(undo_everything(&mut studio), ["Change tempo"], "undo goes back as far as the spoiled step");

    // The next save writes the history as it now is.
    studio.run(Action::Redo);
    save_and_come_back(&mut studio, &file);
    assert_eq!(studio.app.status, "");
    assert_eq!(undo_everything(&mut studio), ["Change tempo"]);
}

#[test]
fn save_asks_for_a_name_the_first_time_and_not_again() {
    let mut studio = Studio::new();
    studio.add("noot.sine");
    studio.keys(&["Ctrl+S"]);
    let picker = studio.app.picker.as_ref().expect("the file list is open");
    assert_eq!(picker.purpose, Purpose::SaveAs);

    studio.run(Action::PickerChoose(studio.folder.join("First")));
    studio.app.wait();
    assert_eq!(studio.app.file(), Some(studio.folder.join("First.noot").as_path()), "the ending is added");
    assert!(studio.app.picker.is_none());

    studio.add("noot.sine");
    studio.keys(&["Ctrl+S"]);
    studio.app.wait();
    assert!(studio.app.picker.is_none() && !studio.app.dirty());
}

#[test]
fn saving_under_a_new_name_takes_the_samples_along() {
    let (mut studio, _) = with_a_sample();
    studio.run(Action::SaveAs(studio.folder.join("One.noot")));
    studio.app.wait();
    studio.run(Action::SaveAs(studio.folder.join("Two.noot")));
    studio.app.wait();
    studio.start_empty();
    studio.run(Action::Open(studio.folder.join("Two.noot")));
    studio.app.wait();
    studio.run(Action::ShowTab(Tab::Pattern));
    assert!(plays_the_sample(&mut studio));
}

#[test]
fn samples_can_be_kept_as_files_beside_the_project() {
    let (mut studio, _) = with_a_sample();
    studio.run(Action::SetSamplesBeside(true));
    let file = studio.folder.join("Beside.noot");
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();
    let kept: Vec<_> = std::fs::read_dir(studio.folder.join("Beside.samples")).unwrap().flatten().collect();
    assert_eq!(kept.len(), 1);
    assert!(kept[0].file_name().to_string_lossy().ends_with("-kick.wav"));

    studio.start_empty();
    studio.run(Action::Open(file));
    studio.app.wait();
    studio.run(Action::ShowTab(Tab::Pattern));
    assert!(plays_the_sample(&mut studio));
}

#[test]
fn unsaved_changes_are_not_thrown_away_without_asking() {
    let mut studio = Studio::new();
    studio.add("noot.sine");
    studio.keys(&["Ctrl+N"]);
    assert!(studio.app.view.start.is_some() && studio.app.dialog.is_none(), "the start screen loses nothing");
    studio.run(Action::CreateProject { template: EMPTY, name: "Next".into(), beside: false });
    let dialog = studio.app.dialog.clone().expect("a question");
    assert_eq!(dialog.title, "Untitled has changes that are not saved");
    assert_eq!(dialog.choices[0].0, "Start a new project and lose them");
    assert_eq!(studio.app.doc().modules.len(), 2, "nothing has happened yet");

    studio.run(Action::CloseDialog);
    assert_eq!(studio.app.doc().modules.len(), 2);

    studio.run(Action::Quit);
    let (label, lose_them) = studio.app.dialog.clone().unwrap().choices[0].clone();
    assert_eq!(label, "Leave and lose them");
    assert!(!studio.app.quit);
    studio.run(lose_them);
    assert!(studio.app.quit);
}

#[test]
fn a_file_that_is_not_a_project_is_refused_with_the_reason() {
    let mut studio = Studio::new();
    let file = studio.folder.join("shopping.noot");
    std::fs::write(&file, "eggs, milk").unwrap();
    studio.run(Action::Open(file));
    let dialog = studio.app.dialog.clone().unwrap();
    assert_eq!((dialog.title.as_str(), dialog.text.as_str()), ("shopping.noot was not opened", "not a noot project"));
    assert_eq!(studio.app.name(), "Untitled", "the project that was open stays open");
}

#[test]
fn a_project_whose_file_has_a_time_signature_that_is_none_opens_in_four_four() {
    let mut studio = Studio::new();
    studio.add("noot.synth");
    // A file that was damaged or changed by hand: no beats in a bar, here and from bar 3 on.
    let mut document = serde_json::to_value(studio.app.doc()).unwrap();
    document["time_signature"] = serde_json::json!([0, 0]);
    document["changes"] =
        serde_json::json!([{"id": 900, "tick": 8 * noot_core::TICKS_PER_BEAT, "to": {"Signature": [0, 4]}}]);
    let file = studio.folder.join("Damaged.noot");
    noot_storage::save(&file, &document).unwrap();

    studio.run(Action::Discard(Box::new(Action::Open(file))));
    assert!(studio.app.dialog.is_none(), "{:?}", studio.app.dialog);
    let doc = studio.app.doc();
    assert_eq!(doc.time_signature, (4, 4));
    assert_eq!(doc.bar_at(12 * noot_core::TICKS_PER_BEAT).time_signature, (4, 4));
    studio.keys(&["Space"]);
    studio.settle();
}

#[test]
fn changes_are_not_given_up_for_a_file_that_is_then_refused() {
    let mut studio = Studio::new();
    studio.add("noot.synth");
    let file = studio.folder.join("shopping.noot");
    std::fs::write(&file, "eggs, milk").unwrap();
    studio.run(Action::Open(file));
    let (_, lose_them) = studio.app.dialog.clone().unwrap().choices[0].clone();
    studio.run(lose_them);
    assert_eq!(studio.app.dialog.clone().unwrap().title, "shopping.noot was not opened");
    assert!(studio.app.dirty(), "the project that stays open still has its changes to save");
}

#[test]
fn the_projects_used_last_are_remembered_for_the_next_session_newest_first() {
    let mut studio = Studio::new();
    let (one, two) = (studio.folder.join("One.noot"), studio.folder.join("Two.noot"));
    for file in [&one, &two] {
        studio.run(Action::SaveAs(file.clone()));
        studio.app.wait();
    }
    studio.run(Action::Open(one.clone()));
    assert_eq!(studio.app.settings().recent, [one.clone(), two.clone()]);

    let next = Studio::in_folder(studio.folder.clone());
    assert_eq!(next.app.settings().recent, [one, two]);
}

#[test]
fn a_project_opened_by_a_name_from_the_folder_the_program_runs_in_is_remembered_by_its_whole_path() {
    let mut studio = Studio::new();
    let file = studio.folder.join("One.noot");
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();

    // The same file, named from the folder that the tests run in: up to the top, and down again.
    let here = std::env::current_dir().unwrap();
    let to_the_top: PathBuf = here.components().skip(1).map(|_| "..").collect();
    let from_here = to_the_top.join(file.strip_prefix("/").unwrap());
    assert!(from_here.is_relative() && from_here.exists());
    let mut next = Studio::in_folder(studio.folder.clone());
    next.run(Action::Open(from_here.clone()));
    assert_eq!(next.app.name(), "One");
    // Another session, started in another folder, finds it by what was remembered. It is
    // remembered once, by its path from the top with no ".." in it.
    let whole = file.canonicalize().unwrap();
    assert_eq!(next.app.settings().recent, std::slice::from_ref(&whole));
    assert_eq!(next.app.file(), Some(whole.as_path()));
}

#[test]
fn work_is_autosaved_to_one_side_and_offered_back_after_a_crash() {
    let mut studio = Studio::new();
    let file = studio.folder.join("Song.noot");
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();

    let kit = studio.add("noot.sampler");
    let kick = studio.wav("kick.wav", 0.5, 2400);
    studio.run(Action::LoadSample { module: kit, slot: 0, path: kick });
    studio.app.wait();
    studio.app.autosave_every = Duration::ZERO;
    studio.app.tick();
    studio.app.wait();
    let side = studio.folder.join("Song.noot.autosave");
    assert!(side.exists() && studio.app.dirty(), "autosave does not count as saving");
    let unsaved = studio.app.doc().clone();
    drop(studio.app);

    // The next session, after the crash.
    let mut next = Studio::in_folder(studio.folder.clone());
    next.run(Action::Open(file.clone()));
    next.app.wait();
    assert_eq!(next.app.doc().modules.len(), 1, "the project as it was saved");
    let dialog = next.app.dialog.clone().expect("recovery is offered");
    assert_eq!(dialog.title, "Song was not closed properly");
    assert_eq!(dialog.choices[0], ("Recover".to_string(), Action::Recover(side.clone())));

    next.run(Action::Recover(side.clone()));
    next.app.wait();
    assert_eq!(next.app.doc(), &unsaved);
    assert_eq!(next.app.undo_label(), Some("Load kick.wav into Sample player"), "the history is recovered too");
    assert!(next.app.dirty() && next.app.file() == Some(file.as_path()), "still to be saved, under its own name");

    next.keys(&["Ctrl+S"]);
    next.app.wait();
    assert!(!side.exists(), "a save makes the autosaved copy out of date");
    next.start_empty();
    next.run(Action::Open(file));
    next.app.wait();
    assert_eq!(next.app.doc(), &unsaved);
    assert!(next.app.dialog.is_none());
}

#[test]
fn a_project_that_was_never_named_is_autosaved_too() {
    let mut studio = Studio::new();
    studio.add("noot.sine");
    studio.app.autosave_every = Duration::ZERO;
    studio.app.tick();
    studio.app.wait();
    let unsaved = studio.app.doc().clone();
    drop(studio.app);

    let mut next = Studio::in_folder(studio.folder.clone());
    let recover = next.app.dialog.clone().expect("recovery is offered at the start").choices[0].1.clone();
    next.run(recover);
    assert_eq!(next.app.doc(), &unsaved);
}

#[test]
fn leaving_properly_clears_the_autosaved_copy() {
    let mut studio = Studio::new();
    studio.add("noot.sine");
    studio.app.autosave_every = Duration::ZERO;
    studio.app.tick();
    studio.app.wait();
    studio.run(Action::Quit);
    let lose_them = studio.app.dialog.clone().unwrap().choices[0].1.clone();
    studio.run(lose_them);

    let next = Studio::in_folder(studio.folder.clone());
    assert!(next.app.dialog.is_none());
}

#[test]
fn an_autosaved_copy_that_is_not_recovered_now_is_offered_again_the_next_time() {
    let mut studio = Studio::new();
    studio.add("noot.sine");
    studio.app.autosave_every = Duration::ZERO;
    studio.app.tick();
    studio.app.wait();
    drop(studio.app);

    // The next session, after the crash: "Not now", a look around, and out again.
    let mut next = Studio::in_folder(studio.folder.clone());
    let (not_now, close) = next.app.dialog.clone().expect("recovery is offered").choices[1].clone();
    assert_eq!(not_now, "Not now");
    next.run(close);
    next.run(Action::Quit);
    assert!(next.app.quit);

    let later = Studio::in_folder(studio.folder.clone());
    assert_eq!(later.app.dialog.clone().expect("it is offered again").choices[0].0, "Recover");
}

#[cfg(unix)]
#[test]
fn a_sample_in_a_folder_whose_name_is_not_text_is_loaded_and_the_settings_say_why_they_were_not_saved() {
    use std::os::unix::ffi::OsStringExt;
    let mut studio = Studio::new();
    let kit = studio.add("noot.sampler");
    // "Mel" with a byte in the middle that is no letter of UTF-8, as on an old disk.
    let folder = studio.folder.join(std::ffi::OsString::from_vec(vec![b'M', 0xe9, b'l']));
    std::fs::create_dir(&folder).unwrap();
    let kick = folder.join("kick.wav");
    std::fs::rename(studio.wav("kick.wav", 0.5, 2400), &kick).unwrap();

    studio.run(Action::Browse(Purpose::Sample { module: kit, slot: 0 }));
    studio.run(Action::PickerChoose(kick));
    assert_eq!(studio.app.status, "The settings were not saved: path contains invalid UTF-8 characters");
    studio.app.wait();
    assert!(studio.app.doc().module(kit).unwrap().samples[0].is_some());
}

#[test]
fn the_file_list_shows_folders_and_the_files_that_could_be_chosen() {
    let mut studio = Studio::new();
    let kit = studio.add("noot.sampler");
    for name in ["b.wav", "A.WAV", "notes.txt", ".hidden.wav"] {
        std::fs::write(studio.folder.join(name), "").unwrap();
    }
    std::fs::create_dir(studio.folder.join("drums")).unwrap();

    studio.run(Action::Browse(Purpose::Sample { module: kit, slot: 3 }));
    studio.run(Action::PickerGo(studio.folder.clone()));
    let picker = studio.app.picker.clone().unwrap();
    let listed: Vec<(&str, bool)> = picker.entries.iter().map(|e| (e.name.as_str(), e.folder)).collect();
    assert_eq!(listed, [("drums", true), ("A.WAV", false), ("b.wav", false)], "folders first, then by name");

    studio.run(Action::PickerGo(studio.folder.join("no such folder")));
    assert_eq!(
        studio.app.picker.as_ref().unwrap().folder,
        studio.folder,
        "a folder that cannot be read is not entered"
    );
    studio.run(Action::ClosePicker);
    assert!(studio.app.picker.is_none());
}

/// A zip file `pack.zip` in the folder of the session, as a sample pack is: a kick in a
/// folder in a folder, a snare beside that folder, a text, and what a Mac adds. Each sound is
/// 2400 frames at one level.
fn a_pack(studio: &Studio) -> PathBuf {
    let sound = |name: &str, level: f32| {
        let file = studio.wav(name, level, 2400);
        let bytes = std::fs::read(&file).unwrap();
        std::fs::remove_file(file).unwrap();
        bytes
    };
    let files = [
        (b"Pack/Kicks/kick.wav".to_vec(), sound("kick.wav", 0.5)),
        (b"Pack/snare.wav".to_vec(), sound("snare.wav", 0.25)),
        (b"Pack/read me.txt".to_vec(), b"words".to_vec()),
        (b"__MACOSX/Pack/._snare.wav".to_vec(), b"no sound".to_vec()),
    ];
    let pack = studio.folder.join("pack.zip");
    std::fs::write(&pack, zip_file::zip(&files)).unwrap();
    pack
}

/// The folder that the file list shows, and each name in it with true for a folder.
fn file_list(studio: &Studio) -> (PathBuf, Vec<(String, bool)>) {
    let picker = studio.app.picker.clone().unwrap();
    (picker.folder, picker.entries.into_iter().map(|entry| (entry.name, entry.folder)).collect())
}

#[test]
fn a_zip_file_is_a_folder_in_a_file_list_that_loads_a_sample() {
    let mut studio = Studio::new();
    let kit = studio.add("noot.sampler");
    let pack = a_pack(&studio);
    studio.run(Action::Browse(Purpose::Sample { module: kit, slot: 0 }));
    studio.run(Action::PickerGo(studio.folder.clone()));
    assert_eq!(file_list(&studio).1, [("pack.zip".to_string(), true)]);

    studio.run(Action::PickerGo(pack.clone()));
    assert_eq!(file_list(&studio), (pack.clone(), vec![("Pack".to_string(), true)]), "not what a Mac adds");
    studio.run(Action::PickerGo(pack.join("Pack")));
    let in_pack = vec![("Kicks".to_string(), true), ("snare.wav".to_string(), false)];
    assert_eq!(file_list(&studio), (pack.join("Pack"), in_pack), "folders first, and no file but a sound");
    studio.run(Action::PickerGo(pack.join("Pack/Kicks")));
    assert_eq!(file_list(&studio), (pack.join("Pack/Kicks"), vec![("kick.wav".to_string(), false)]));

    // "Up" goes to the folder above: out of the zip file in the end.
    studio.run(Action::PickerGo(pack.parent().unwrap().into()));
    assert_eq!(file_list(&studio).0, studio.folder);

    studio.run(Action::PickerGo(pack.join("Pack/Hats")));
    assert_eq!(studio.app.status, "pack.zip has no folder Pack/Hats");
    assert_eq!(file_list(&studio).0, studio.folder, "a folder that is not there is not entered");
}

#[test]
fn a_sample_in_a_zip_file_goes_into_a_slot_and_onto_the_bench() {
    let mut studio = Studio::new();
    let kit = studio.add("noot.sampler");
    let pack = a_pack(&studio);
    studio.run(Action::Browse(Purpose::Sample { module: kit, slot: 0 }));
    studio.run(Action::PickerChoose(pack.join("Pack/Kicks/kick.wav")));
    studio.app.wait();
    let in_slot = studio.app.doc().module(kit).unwrap().samples[0].clone().unwrap();
    let sound = studio.app.sample(kit, 0).unwrap();
    assert_eq!((in_slot.name.as_str(), sound.frames(), sound.data[0]), ("kick.wav", 2400, 0.5));

    // The next list opens where that sample came from: in the zip file.
    studio.run(Action::Browse(Purpose::Bench));
    assert_eq!(file_list(&studio).0, pack.join("Pack/Kicks"));
    studio.run(Action::PickerChoose(pack.join("Pack/snare.wav")));
    studio.app.wait();
    let (bench, on_bench) = (studio.app.doc().bench[0].id, studio.app.doc().bench[0].sample.clone());
    let sound = studio.app.sound_at(noot_app::Place::Bench(bench)).unwrap();
    assert_eq!((on_bench.name.as_str(), sound.frames(), sound.data[0]), ("snare.wav", 2400, 0.25));

    // The zip file has changed since: the folder that was remembered is not in it.
    std::fs::write(&pack, zip_file::zip(&[(b"other.wav".to_vec(), Vec::new())])).unwrap();
    studio.run(Action::Browse(Purpose::Bench));
    assert!(file_list(&studio).0.is_dir(), "the list starts at a folder of the disk");
}

#[test]
fn a_zip_file_is_no_folder_where_no_sample_is_loaded() {
    let mut studio = Studio::new();
    let kit = studio.add("noot.sampler");
    let pack = a_pack(&studio);
    studio.run(Action::Browse(Purpose::Sample { module: kit, slot: 0 }));
    studio.run(Action::PickerChoose(pack.join("Pack/snare.wav")));
    studio.app.wait();

    // A copy of a sample is not saved into a zip file: that list starts beside the zip file.
    studio.run(Action::EditSample { module: kit, slot: 0 });
    let zip_file = |studio: &Studio| file_list(studio).1.into_iter().find(|(name, _)| name == "pack.zip");
    studio.run(Action::Browse(Purpose::SampleCopy));
    assert_eq!((file_list(&studio).0, zip_file(&studio)), (studio.folder.clone(), None), "it is not listed");
    studio.run(Action::PickerGo(pack.clone()));
    assert_eq!(file_list(&studio).0, studio.folder, "and it is not entered");
    studio.run(Action::ClosePicker);

    // A voice bank can be a zip file: it is a file to choose there, as before.
    let singer = studio.add("noot.uta");
    studio.run(Action::Browse(Purpose::Sample { module: singer, slot: 0 }));
    studio.run(Action::PickerGo(studio.folder.clone()));
    assert_eq!(zip_file(&studio), Some(("pack.zip".to_string(), false)));
}

#[test]
fn a_file_that_is_named_as_a_zip_file_and_is_none_is_not_entered() {
    let mut studio = Studio::new();
    let notes = studio.folder.join("notes.zip");
    std::fs::write(&notes, "These are notes, and no zip file.").unwrap();
    studio.run(Action::Browse(Purpose::Bench));
    studio.run(Action::PickerGo(studio.folder.clone()));
    assert_eq!(file_list(&studio).1, [("notes.zip".to_string(), true)]);
    studio.run(Action::PickerGo(notes.clone()));
    assert_eq!(studio.app.status, "notes.zip is not a zip file");
    assert_eq!(file_list(&studio).0, studio.folder);
}

#[test]
fn a_dot_in_a_name_that_is_typed_is_part_of_the_name() {
    let mut studio = Studio::new();
    studio.run(Action::Browse(Purpose::SaveAs));
    studio.run(Action::PickerChoose(studio.folder.join("Song v1.2 final")));
    studio.app.wait();
    assert_eq!(studio.app.file(), Some(studio.folder.join("Song v1.2 final.noot").as_path()));

    studio.run(Action::Browse(Purpose::Copy));
    studio.run(Action::PickerChoose(studio.folder.join("Song v1.3")));
    studio.app.wait();
    assert!(studio.folder.join("Song v1.3.noot").exists());
}

#[test]
fn the_file_list_opens_where_the_last_file_was_chosen() {
    let mut studio = Studio::new();
    studio.run(Action::Browse(Purpose::SaveAs));
    studio.run(Action::PickerChoose(studio.folder.join("Here.noot")));
    studio.app.wait();
    studio.run(Action::Browse(Purpose::Open));
    let picker = studio.app.picker.clone().unwrap();
    assert_eq!(picker.folder, studio.folder);
    assert!(picker.entries.iter().any(|e| e.name == "Here.noot"));
}

#[test]
fn sound_card_settings_take_effect_at_once_and_are_remembered() {
    let (mut studio, _) = with_a_sample();
    assert_eq!(studio.app.settings().audio, AudioSettings::default());
    assert!((studio.app.settings().audio.delay_ms() - 5.33).abs() < 0.01);

    let wanted = AudioSettings { rate: 44_100, frames: 128, ..Default::default() };
    studio.run(Action::SetAudio(wanted.clone()));
    assert_eq!(studio.app.status, "The sound card was started again");
    assert!(plays_the_sample(&mut studio), "the project plays on the new engine");

    let next = Studio::in_folder(studio.folder.clone());
    assert_eq!(next.app.settings().audio, wanted);
}

#[test]
fn the_look_is_remembered() {
    let mut studio = Studio::new();
    studio.run(Action::SetDark(true));
    assert!(Studio::in_folder(studio.folder.clone()).app.settings().dark);
}

/// One file for every save format there has ever been: `format-N.noot` was saved by a version
/// that wrote format N, and is never saved again.
fn corpus(format: u32) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../noot-storage/tests/corpus/format-{format}.noot"))
}

/// A session that has opened a copy of the corpus file for a format.
fn opened_from_the_corpus(format: u32) -> Studio {
    let mut studio = Studio::new();
    let copy = studio.folder.join("old.noot");
    std::fs::copy(corpus(format), &copy).unwrap();
    studio.run(Action::Open(copy));
    studio.app.wait();
    assert_eq!(studio.app.dialog, None, "format {format}");
    studio
}

/// Saves a project that holds one of everything a project can hold: a sample player with a
/// sample, a synth, links, a pattern with a note, a volume and an effect, a song with two
/// blocks, a loop, a marker, a change of tempo and one of time signature, a delay with its
/// time held in beats, a link with a pan, a gate and a compressor, an LFO that moves the mix
/// of the delay and has a line for its depth drawn in a pattern of its own, a letter called
/// Sweep that moves the cutoff of the synth over a part of its range with a column in the
/// pattern of the synth, a letter that chooses the first wave of the synth, the switch that
/// keeps knobs as automation tracks, a key, two chords and a change of key that took
/// one of them with it, a chord progression, a pattern that follows the chords with a pinned
/// note and a mapping of its own, a variation of that pattern, a block that plays the two in
/// turn, a note with a chance and a condition, a group of two modules, a sample cut into
/// slices and edited since it was loaded, an LFO with the random shape, a reverb of the plate
/// type, a delay with its tape character on, an SF2 player with an instrument out of a
/// SoundFont file, a group whose patterns play its two sources, a VocalNoot with words
/// in two of its slots, a track that was given another slot, a word that was put right and a
/// slot that is sung one syllable for each note, a comma in its second slot at which it takes
/// a loud breath, an organ with a drawbar pulled out and its
/// speaker turning fast, a chip synth that is rough, a noise source that sounds all the time,
/// a drum synth of ten drums with its toms tuned up, a wavetable synth that plays a table cut
/// from a sample, a long file player with a block as long as its file, a looper with a take in
/// its first slot that plays backwards, a routing matrix that sends it one way and has two
/// ways saved to its third slot, the
/// controllers for both and for the tempo, a clip player with a clip of three beats, a group
/// with a volume, a pan and a solo, a track that one module plays alone, makeup gain on a link,
/// a plugin with a state of its own, a row with two effects, a sample recorder with the slot
/// it records into, an automation track that takes the resonance of the synth up over the
/// first four bars of the song, tuned percussion that plays kettledrums with more of their
/// sub-bass, a beat slicer that plays the loop in its second slot in sync with the tempo, an
/// effects loop with a filter on its dry way, and the history of how it was made.
/// Run by hand, once, when `FORMAT` goes up: `cargo test -p noot-app --test files -- --ignored`
#[test]
#[ignore]
fn add_this_format_to_the_corpus() {
    let path = corpus(FORMAT);
    assert!(!path.exists(), "a corpus file is never saved again");
    let (mut studio, kit) = with_a_sample();
    studio.run(Action::EditSample { module: kit, slot: 0 });
    studio.run(Action::SetSampleSnap(noot_app::SnapTo::Off));
    studio.run(Action::SelectInSample { from: 600, to: 1800 });
    studio.run(Action::SetSampleLoop(true));
    // The sample is cut into three slices.
    studio.run(Action::SelectInSample { from: 800, to: 800 });
    studio.run(Action::AddSlice);
    studio.run(Action::SelectInSample { from: 1600, to: 1600 });
    studio.run(Action::AddSlice);
    // And made quieter: it knows the sound it was loaded as.
    studio.run(Action::Sample(SampleEdit::Gain(-6.0)));
    studio.run(Action::ShowTab(Tab::Modules));
    studio.run(Action::SetTempo { tempo: 110.0, done: true });
    let synth = studio.add_wired("noot.synth");
    studio.run(Action::RenameModule { id: synth, name: "Lead".into() });
    studio.run(Action::AddPattern(synth));
    studio.run(Action::EnterNote(4));
    // The cursor moves on after each cell, so it is put back for each column.
    (0..3).for_each(|column| studio.run(Action::ShowColumn { column, show: true }));
    for (part, typed) in [(1, "40"), (3, "Q80"), (6, "60"), (8, "20"), (10, "-15")] {
        studio.run(Action::SetCursor { cursor: Cursor { row: 0, track: 0, part }, select: false });
        typed.chars().for_each(|c| studio.run(Action::Type(c)));
    }
    let cutoff = noot_doc::ParamRef { module: synth, param: synth::CUTOFF };
    studio.run(Action::AssignLetter { letter: 'A', target: cutoff, alone: false });
    studio.run(Action::NameLetter { letter: 'A', name: "Sweep".into() });
    let narrow = noot_doc::How::Range { min: 0.25, max: 0.75, curve: Curve::Log, inverse: true };
    studio.run(Action::SetAssignment { letter: 'A', target: cutoff, how: narrow, done: true });
    let wave = noot_doc::ParamRef { module: synth, param: synth::WAVE_1 };
    studio.run(Action::AssignLetter { letter: 'B', target: wave, alone: false });
    studio.run(Action::LetterColumn('A'));
    studio.run(Action::SetCursor { cursor: Cursor { row: 0, track: 4, part: 1 }, select: false });
    "80".chars().for_each(|c| studio.run(Action::Type(c)));
    studio.run(Action::SetKnobsToTracks(true));
    studio.run(Action::SetSwing(Some(16)));
    studio.run(Action::SetSongSwing(8));
    let lead = studio.app.pattern().unwrap().id;
    let beats = noot_core::TICKS_PER_BEAT;
    studio.run(Action::AddBlock { pattern: lead, start: 0 });
    studio.run(Action::AddBlock { pattern: lead, start: 16 * beats });
    let Selected::Block(second) = studio.app.view.selected else { panic!("no block was added") };
    studio.run(Action::TrimBlock { id: second, start: 20 * beats, done: true });
    studio.run(Action::SetLoop { region: Some((0, 16 * beats)), done: true });
    studio.run(Action::AddMarker { tick: 16 * beats, name: "Chorus".into() });
    studio.run(Action::AddChange { tick: 16 * beats, to: ChangeTo::Tempo(140.0) });
    studio.run(Action::AddChange { tick: 24 * beats, to: ChangeTo::Signature(3, 4) });
    let delay = studio.add_wired("noot.delay");
    studio.run(Action::AddLink { from: synth, to: delay });
    studio.run(Action::HoldInBeats { module: delay, param: 0, on: true });
    studio.run(Action::SetBeats { module: delay, param: 0, beats: 0.5, done: true });
    let into_the_delay = studio.app.doc().links.last().unwrap().id;
    studio.run(Action::SetLinkPan { id: into_the_delay, pan: -0.25, done: true });
    let gate = Some(Gate { level: -50.0, release: 200.0 });
    studio.run(Action::SetLinkGate { id: into_the_delay, gate, done: true });
    let dynamics = Some(Dynamics::Compressor { threshold: -12.0, ratio: 3.0, makeup: 0.0 });
    studio.run(Action::SetLinkDynamics { id: into_the_delay, dynamics, done: true });
    studio.run(Action::SetModuleVolume { id: synth, volume: -4.5, done: true });
    studio.run(Action::SetModulePan { id: synth, pan: 0.4, done: true });
    let lfo = studio.add("noot.lfo");
    studio.run(Action::AddControl { from: lfo, to: delay, param: delay::MIX });
    let Selected::Link(moving) = studio.app.view.selected else { panic!("no control link was added") };
    let control = Control { min: 0.1, max: 0.6, multiplier: 0.5, curve: Curve::Exp };
    studio.run(Action::SetControl { id: moving, control, done: true });
    studio.run(Action::AddPattern(lfo));
    studio.run(Action::AddLine(lfo::DEPTH));
    studio.run(Action::SetLinePoint { param: lfo::DEPTH, point: None, tick: 8 * beats, knob: 0.25, done: true });
    // A second LFO, with the random shape, that glides for half of each turn.
    let chance = studio.add("noot.lfo");
    studio.run(Action::SetParam { module: chance, param: lfo::SHAPE, value: lfo::RANDOM as f32, done: true });
    studio.run(Action::SetParam { module: chance, param: lfo::SMOOTH, value: 0.5, done: true });
    // The delay has its tape character on, and a reverb of the plate type comes after it.
    studio.run(Action::SetParam { module: delay, param: delay::TAPE, value: 1.0, done: true });
    let plate = studio.add_wired("noot.reverb");
    studio.run(Action::AddLink { from: delay, to: plate });
    studio.run(Action::SetParam { module: plate, param: reverb::TYPE, value: reverb::PLATE as f32, done: true });
    studio.run(Action::TagParam { module: synth, param: synth::CUTOFF, on: true });
    studio.run(Action::TagParam { module: delay, param: delay::MIX, on: true });
    let cutoff = ParamRef { module: synth, param: synth::CUTOFF };
    studio.run(Action::AddController { new: NewController::Knob(cutoff), pos: Some([20.0, 20.0]) });
    studio.run(Action::AddController { new: NewController::Switch, pos: None });
    studio.run(Action::AddController { new: NewController::Scene, pos: None });
    let Selected::Controller(scene) = studio.app.view.selected else { panic!("no scene was added") };
    let ControllerKind::Scene { places, .. } = studio.app.doc().controller(scene).unwrap().1.kind.clone() else {
        panic!("not a scene")
    };
    studio.run(Action::SetController { id: scene, kind: ControllerKind::Scene { places, fade: 2.0 }, done: true });
    // A take: with record on, the knob for the cutoff is turned a second into the song.
    let knob = studio.app.desk().unwrap().controllers[0].id;
    studio.run(Action::SetSongMode(true));
    studio.run(Action::ToggleRecord);
    studio.settle();
    studio.run(Action::Play);
    studio.sound(RATE);
    studio.run(Action::PlayController { id: knob, at: [0.75, 0.0], done: true });
    studio.run(Action::Stop);
    studio.app.tick();
    // Two controls of MIDI hardware are learned: one for the knob, one for a setting of the lead.
    for (control, target) in [(20, MidiTarget::Controller { id: knob, axis: 0 }), (21, MidiTarget::Param(cutoff))] {
        studio.run(Action::LearnMidi(target));
        studio.app.live().control(0, control, 64);
        studio.app.tick();
    }
    // A song in A minor with two chords, and a change of key that takes the second up a tone.
    let key = |studio: &mut Studio, target, name: &str| {
        studio.run(Action::ShowKeyPicker(target));
        let picker = studio.app.key_picker.unwrap();
        studio.run(Action::SetKeyPicker(KeyPicker { key: name.parse().unwrap(), chords: true, ..picker }));
        studio.run(Action::ChooseKey);
    };
    key(&mut studio, KeyFor::Song, "A minor");
    for (bar, name) in ["Am7", "E/G#"].iter().enumerate() {
        let chord = name.parse().unwrap();
        studio.run(Action::AddChord { start: bar as i64 * 16 * beats, length: 16 * beats, chord });
    }
    key(&mut studio, KeyFor::New(16 * beats), "B Dorian");
    // A chord progression that is kept with the project.
    for name in ["Am", "F add6", "G/B"] {
        studio.run(Action::TypeChord(name.into()));
    }
    let verse = Progression { name: "Verse".into(), ..studio.app.view.progression.clone() };
    studio.run(Action::SetProgression(verse));
    studio.run(Action::SaveProgression);
    // The pattern of the lead follows the chords. Its note is pinned, and under the second
    // chord of the song an E plays as an F.
    studio.run(Action::SelectPattern(lead));
    studio.run(Action::SetCursor { cursor: Cursor { row: 0, track: 0, part: 0 }, select: false });
    studio.run(Action::SetFollow(FollowMode::Smart));
    studio.run(Action::PinNote);
    let second = studio.app.doc().chords[1].chord;
    studio.run(Action::AddOwnMapping(second));
    studio.run(Action::SetOwnMapping { which: 0, to: 5 });
    // A variation of that pattern: a note of its own on the second beat, a quieter first
    // note, and the first block of the song plays the pattern and then the variation.
    studio.run(Action::AddVariationHere);
    studio.run(Action::SetCursor { cursor: Cursor { row: 4, track: 0, part: 0 }, select: false });
    studio.run(Action::EnterNote(7));
    studio.run(Action::SetCursor { cursor: Cursor { row: 0, track: 0, part: 1 }, select: false });
    "20".chars().for_each(|c| studio.run(Action::Type(c)));
    let first = studio.app.doc().lanes.iter().flat_map(|lane| &lane.blocks).find(|b| b.pattern == lead).unwrap().id;
    studio.run(Action::SetBlockOrder { id: first, order: "1 2".into() });
    // The note of the variation plays half the time, on the second of every four times round.
    (3..5).for_each(|column| studio.run(Action::ShowColumn { column, show: true }));
    for (part, typed) in [(12, "50"), (14, "24")] {
        studio.run(Action::SetCursor { cursor: Cursor { row: 4, track: 0, part }, select: false });
        typed.chars().for_each(|c| studio.run(Action::Type(c)));
    }
    // The lead and the kit in a group that is kept open and split out, with a knob of the
    // lead on its box.
    studio.run(Action::Select(Selected::Module(synth)));
    studio.run(Action::SelectAlso(kit));
    studio.run(Action::GroupSelected);
    let band = studio.app.doc().groups[0].id;
    studio.run(Action::RenameGroup { id: band, name: "Band".into() });
    studio.run(Action::ShowOutside { group: band, param: ParamRef { module: synth, param: 0 }, show: true });
    studio.run(Action::KeepOpen { id: band, keep: true });
    studio.run(Action::SplitGroup { id: band, split: true });
    // An SF2 player with the second instrument of a SoundFont file. The file is named from
    // the folder the test runs in, so that the project does not hold a path of this machine.
    let keys = studio.add_wired(SF2_PLAYER);
    std::fs::write("Tiny.sf2", sound_font::tiny().bytes()).unwrap();
    studio.run(Action::LoadSample { module: keys, slot: 0, path: "Tiny.sf2".into() });
    studio.app.wait();
    studio.run(Action::ChooseInstrument { module: keys, instrument: 1 });
    studio.app.wait();
    std::fs::remove_file("Tiny.sf2").unwrap();
    // The SF2 player and a sine in a group with patterns that play both.
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::Select(Selected::Module(keys)));
    studio.run(Action::SelectAlso(sine));
    studio.run(Action::GroupSelected);
    let Selected::Group(pad) = studio.app.view.selected else { panic!("no group was made") };
    studio.run(Action::RenameGroup { id: pad, name: "Pad".into() });
    // A VocalNoot with words in its first and third slots. Its second track sings the
    // third slot, and the name in it is said as it was typed.
    let singer = studio.add_wired("noot.vocal");
    studio.run(Action::SetWords { module: singer, slot: 0, text: "Ooh(Aah)".into(), done: true });
    studio.run(Action::SetWords { module: singer, slot: 2, text: "My[C4:2] name[G4:2] is Miku".into(), done: true });
    studio.run(Action::SingSlot { module: singer, track: 1, slot: 2 });
    studio.run(Action::SayAs { word: "Miku".into(), sounds: "m ee - k oo".into() });
    // Its first slot is sung one syllable for each note, and its tracks stop after the last.
    studio.run(Action::SingByNote { module: singer, slot: 0, on: true });
    studio.run(Action::SetParam { module: singer, param: noot_modules::vocal::AFTER, value: 1.0, done: true });
    // Its second slot has a comma, and the breath that it takes there is loud.
    studio.run(Action::SetWords { module: singer, slot: 1, text: "La, la".into(), done: true });
    studio.run(Action::SetParam { module: singer, param: noot_modules::vocal::BREATHS, value: 0.8, done: true });
    // The small sources: an organ, a chip synth, a noise source and a drum synth.
    use noot_modules::{chip, drums, noise, organ};
    let set = |studio: &mut Studio, module, param, value| {
        studio.run(Action::SetParam { module, param, value, done: true });
    };
    let keys = studio.add_wired("noot.organ");
    set(&mut studio, keys, 3, 6.0);
    set(&mut studio, keys, organ::SPEAKER, organ::FAST);
    let chip = studio.add_wired("noot.chip");
    set(&mut studio, chip, chip::ROUGH, chip::ROUGHLY);
    let hiss = studio.add_wired("noot.noise");
    set(&mut studio, hiss, noise::SOUNDS, noise::ALWAYS);
    set(&mut studio, hiss, noise::VOLUME, -40.0);
    let kit = studio.add_wired("noot.drums");
    set(&mut studio, kit, drums::TOM_PITCH, 140.0);
    // A wavetable synth, a quarter of the way through a table cut from a sample.
    use noot_modules::wavetable;
    let waves = studio.add_wired("noot.wavetable");
    let sound = studio.wav("waves.wav", 0.5, 3 * 2048);
    studio.run(Action::LoadSample { module: waves, slot: 0, path: sound });
    studio.app.wait();
    set(&mut studio, waves, wavetable::TABLE, wavetable::FROM_SAMPLE as f32);
    set(&mut studio, waves, wavetable::POSITION, 0.25);
    // A long file player with a file of two seconds, and a block as long as the file. The
    // project keeps where the file is. The file is not kept with the corpus.
    let player = studio.add_wired("noot.file");
    let take = studio.wav("a take that was not kept.wav", 0.5, 2 * RATE);
    studio.run(Action::LoadSample { module: player, slot: 0, path: take.clone() });
    studio.app.wait();
    studio.run(Action::AddBlockOn { module: player, start: 0 });
    // A pattern of three beats that is fitted to play twice as fast, in a block of two bars
    // that starts it again at every bar.
    studio.run(Action::AddPattern(chip));
    studio.run(Action::SetRows(12));
    let fitted = studio.app.pattern().unwrap().id;
    studio.run(Action::SetFit { pattern: fitted, fit: "2:1".into() });
    studio.run(Action::AddBlock { pattern: fitted, start: 0 });
    let Selected::Block(block) = studio.app.view.selected else { panic!("no block was added") };
    studio.run(Action::ResizeBlock { id: block, length: 8 * beats, done: true });
    studio.run(Action::SetBlockRestart { id: block, bars: 1 });
    // An envelope that the notes of the chip synth start, upside down, and a chord generator
    // that plays the chip synth minor chords. A step sequencer with a value, a drawn curve
    // with a line, maths that multiplies, note to value that reads how hard a note is
    // played, MIDI CC, and a follower that reads the pitch of the chip synth.
    use noot_modules::{chord, curve, envelope, follower, maths, midi_cc, note_value, steps};
    let shape = studio.add("noot.envelope");
    studio.run(Action::AddNoteLink { from: chip, to: shape });
    set(&mut studio, shape, envelope::INVERSE, 1.0);
    let chords = studio.add("noot.chord");
    studio.run(Action::AddNoteLink { from: chords, to: chip });
    set(&mut studio, chords, chord::CHORD, chord::MINOR);
    let sequencer = studio.add("noot.steps");
    set(&mut studio, sequencer, steps::FIRST + 2, -0.5);
    let drawn = studio.add("noot.curve");
    studio.run(Action::AddPattern(drawn));
    studio.run(Action::AddLine(curve::VALUE));
    let sum = studio.add("noot.maths");
    set(&mut studio, sum, maths::DOES, maths::MULTIPLY);
    studio.run(Action::AddControl { from: sequencer, to: sum, param: maths::A });
    let reads = studio.add("noot.note_value");
    set(&mut studio, reads, note_value::READS, note_value::VELOCITY);
    let cc = studio.add("noot.midi_cc");
    set(&mut studio, cc, midi_cc::VALUE, 0.75);
    let listener = studio.add("noot.follower");
    studio.run(Action::AddLink { from: chip, to: listener });
    set(&mut studio, listener, follower::READS, follower::TONE as f32);
    // The group with the SF2 player has a pattern of its own with a note, and a block of it
    // in the song. The wavetable synth plays the part of the chip synth, and the noise source
    // plays none.
    studio.run(Action::AddGroupPattern(pad));
    studio.run(Action::EnterNote(0));
    studio.run(Action::AddGroupBlock { group: pad, start: 0 });
    studio.run(Action::SetPlays { module: waves, plays: Plays::Part(chip) });
    studio.run(Action::SetPlays { module: hiss, plays: Plays::Nothing });
    // A plugin that has kept something of its own: the test sine, with its octave up.
    let plugins = studio.folder.join("plugins");
    noot_test_plugin::copy_to(&plugins);
    let cache = studio.folder.join("plugins.json");
    let look = move |_: &[_], all| {
        noot_plugins::scan::look(std::slice::from_ref(&plugins), &cache, all, &noot_plugins::scan::describe)
    };
    studio.app.set_plugins(Vec::new(), std::sync::Arc::new(look));
    studio.app.wait();
    let plugin = studio.add("clap:test.sine");
    studio.settle();
    set(&mut studio, plugin, 2, 1.0);
    studio.settle();
    studio.settle();
    // A looper that has recorded two beats from the sound card into its first slot, and
    // a routing matrix that sends them two ways.
    use noot_modules::{looper, matrix};
    let input = studio.add("noot.in");
    let loops = studio.add("noot.looper");
    studio.run(Action::AddLink { from: input, to: loops });
    set(&mut studio, loops, looper::TEMPO, 0.0);
    set(&mut studio, loops, looper::STARTS, 2.0);
    studio.settle();
    let press = |button| Action::PressLoop { module: loops, slot: 0, button };
    studio.run(press(noot_module_api::looper::RECORD));
    studio.with(&vec![0.25; 2 * 60 * RATE / 110]);
    studio.run(press(noot_module_api::looper::PLAY));
    studio.with(&vec![0.0; RATE / 2]);
    studio.app.wait();
    studio.app.tick();
    studio.run(press(noot_module_api::looper::STOP));
    set(&mut studio, loops, looper::BACKWARDS, 1.0);
    let ways = studio.add_wired("noot.matrix");
    studio.run(Action::AddLink { from: loops, to: ways });
    set(&mut studio, ways, matrix::LEVEL + 1, 40.0);
    // The two ways are saved to the third slot of the matrix, and the grid then sends it one way.
    studio.run(Action::SaveSlot { module: ways, slot: 2 });
    set(&mut studio, ways, matrix::LEVEL + 1, 0.0);
    for new in [NewController::Loops(loops), NewController::Grid(ways), NewController::Tempo] {
        studio.run(Action::AddController { new, pos: None });
    }
    // A scene of the launcher, with what follows the first of its slots and a button for it.
    studio.run(Action::AddScene);
    studio.run(Action::SetLaunchTiming(Timing::Beat));
    let scene = studio.app.doc().launcher.scenes[0].clone();
    let follow = Some(FollowOn { after: 3, to: FollowTo::RandomVariation });
    studio.run(Action::SetFollowOn { scene: scene.id, part: *scene.slots.keys().next().unwrap(), follow });
    studio.run(Action::AddController { new: NewController::Launch { scene: scene.id, part: None }, pos: None });
    // The keys are split between the lead, which is played an octave higher, and the kit.
    studio.run(Action::AddZone(synth));
    studio.run(Action::AddZone(kit));
    for (at, (plays, low, high, up)) in [(synth, 60, 127, 12), (kit, 0, 59, 0)].into_iter().enumerate() {
        studio.run(Action::SetZone { at, zone: KeyZone { plays, low, high, up }, done: true });
    }
    studio.run(Action::AddController { new: NewController::Play(None), pos: None });
    // The take in a clip player.
    let clips = studio.add_wired("noot.clip");
    studio.run(Action::LoadSample { module: clips, slot: 1, path: take.clone() });
    studio.app.wait();
    set(&mut studio, clips, clip::BEATS + 1, 3.0);
    // The group with patterns of its own is turned down, moved aside and soloed, and its first
    // track is played by the sine alone. The compressor of the link makes up what it takes.
    let pad = studio.app.doc().groups.iter().find(|group| group.name == "Pad").unwrap().clone();
    studio.run(Action::SetModuleVolume { id: pad.id, volume: -3.0, done: true });
    studio.run(Action::SetModulePan { id: pad.id, pan: 0.25, done: true });
    studio.run(Action::Toggle(pad.id, Flag::Solo));
    studio.run(Action::SelectPattern(pad.pattern.unwrap()));
    let sine = studio.app.doc().players(pad.id).find(|module| module.kind == "noot.sine").unwrap().id;
    studio.run(Action::SetTrackPlayer { track: 0, player: Some(sine) });
    let dynamics = Some(Dynamics::Compressor { threshold: -12.0, ratio: 3.0, makeup: 4.5 });
    studio.run(Action::SetLinkDynamics { id: into_the_delay, dynamics, done: true });
    // An AutoNoot with a recording of one note, an A, which was put on a C by hand.
    let voice = studio.add_wired("noot.vocalnoot");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 16_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let sung = studio.folder.join("ah.wav");
    let mut wav = hound::WavWriter::create(&sung, spec).unwrap();
    let saw = |n: usize| ((n as f64 * 220.0 / 16_000.0).fract() * 16_000.0 - 8_000.0) as i16;
    (0..8_000).for_each(|n| wav.write_sample(saw(n)).unwrap());
    wav.finalize().unwrap();
    studio.run(Action::LoadSample { module: voice, slot: 0, path: sung });
    studio.app.wait();
    studio.settle();
    studio.run(Action::EditVoice(voice));
    studio.run(Action::PutNoteOn { note: 0, pitch: 60.0, done: true });
    studio.run(Action::SelectVoiceNote(Some((0, 60.0))));
    studio.run(Action::CutNote);
    studio.settle();
    studio.run(Action::MoveNoteEnd { note: 0, which: 1, to: 70.0, done: true });
    studio.run(Action::KeepOfNote { which: 0, share: 0.5 });
    // The pattern of the lead has a second effect column, with an effect in its first row
    // beside the one that was there. And a sample recorder records into the second slot of
    // the sample player.
    studio.run(Action::SelectPattern(lead));
    studio.run(Action::SetEffectColumns(2));
    let second = Cursor { row: 0, track: 0, part: noot_app::effect_part(1) };
    studio.run(Action::SetCursor { cursor: second, select: false });
    "C30".chars().for_each(|c| studio.run(Action::Type(c)));
    let player = studio.app.doc().modules.iter().find(|module| module.kind == "noot.sampler").unwrap().id;
    let recorder = studio.add("noot.sample_recorder");
    studio.run(Action::RecordInto { module: recorder, into: Some((player, 1)) });
    // An automation track: the resonance of the lead goes from nothing to half way up its
    // knob over the first four bars of the song.
    studio.run(Action::AddAutomation { module: synth, param: synth::RESONANCE });
    let track = studio.app.doc().automation[0].id;
    studio.run(Action::SetAutomationPoint { track, point: Some(0), tick: 0, knob: 0.0, done: true });
    studio.run(Action::SetAutomationPoint { track, point: None, tick: 16 * beats, knob: 0.5, done: true });
    // Tuned percussion that plays kettledrums, with more of their sub-bass.
    let kettle = studio.add_wired("noot.bars");
    studio.run(Action::SetParam { module: kettle, param: bars::TYPE, value: bars::TIMPANI, done: true });
    studio.run(Action::SetParam { module: kettle, param: bars::TUBE, value: 0.75, done: true });
    // A beat slicer whose notes play the loop in its second slot, in sync with the tempo.
    let slicer = studio.add_wired("noot.slicer");
    let breaks = studio.wav("breaks.wav", 0.5, 4800);
    studio.run(Action::LoadSample { module: slicer, slot: 1, path: breaks });
    studio.app.wait();
    studio.run(Action::SetParam { module: slicer, param: slicer::SLOT, value: 1.0, done: true });
    studio.run(Action::SetParam { module: slicer, param: slicer::SYNC, value: 1.0, done: true });
    // An effects loop with a filter on its dry way: the link back finds the dry return.
    let (around, tone) = (studio.add_wired("noot.effects_loop"), studio.add("noot.filter"));
    studio.run(Action::RenameModule { id: tone, name: "Dry tone".into() });
    studio.run(Action::AddLinkFrom { from: around, output: effects_loop::DRY_SEND, to: tone, input: 0 });
    studio.run(Action::AddLink { from: tone, to: around });
    studio.run(Action::SaveAs(path));
    studio.app.wait();
    assert!(!studio.app.dirty(), "{}", studio.app.status);
    std::fs::remove_file(take).unwrap();
}

#[test]
fn every_past_format_still_opens_in_the_program() {
    for format in 0..=FORMAT {
        let studio = opened_from_the_corpus(format);
        assert_eq!(studio.app.doc().tempo, 110.0, "format {format}");
    }
}

#[test]
fn a_project_saved_in_format_2_opens_with_everything_it_held() {
    let mut studio = opened_from_the_corpus(2);
    let doc = studio.app.doc().clone();
    let kinds: Vec<&str> = doc.modules.iter().map(|m| m.kind.as_str()).collect();
    assert_eq!(kinds, ["noot.out", "noot.sampler", "noot.synth"]);
    assert_eq!(doc.links.len(), 2, "each of the two into the main output");
    assert_eq!(doc.modules[1].samples[0].as_ref().unwrap().name, "kick.wav");

    let lead = doc.patterns.iter().find(|p| p.module == doc.modules[2].id).unwrap();
    assert_eq!((doc.modules[2].name.as_str(), lead.rows, lead.tracks.len()), ("Lead", 64, 4));
    let effect = Some(Effect { command: 'Q', value: 0x80 });
    // The volume was 40 of 7F in the file, which is 81 of FF.
    let written = Cell { note: Note::On(64), volume: Some(0x81), effect, ..Cell::default() };
    assert_eq!(lead.tracks[0].cells.get(&0), Some(&written));

    assert_eq!(studio.app.undo_label(), None, "format 2 kept no history");

    studio.run(Action::Toggle(doc.modules[1].id, noot_app::Flag::Solo));
    assert!(plays_the_sample(&mut studio), "the sample came out of the file with the project");
}

#[test]
fn a_project_saved_in_format_4_opens_with_its_song() {
    let mut studio = opened_from_the_corpus(4);
    let doc = studio.app.doc().clone();
    let beats = noot_core::TICKS_PER_BEAT;
    let lead = doc.patterns.iter().find(|p| p.name == "Pattern 1" && p.module == doc.modules[2].id).unwrap();

    assert_eq!(doc.lanes.len(), 1);
    assert_eq!(doc.lanes[0].module, doc.modules[2].id);
    let blocks: Vec<_> = doc.lanes[0].blocks.iter().map(|b| (b.pattern, b.start, b.length, b.offset)).collect();
    assert_eq!(blocks, [(lead.id, 0, 16 * beats, 0), (lead.id, 20 * beats, 12 * beats, 4 * beats)]);
    assert_eq!(doc.loop_region, Some((0, 16 * beats)));
    assert_eq!((doc.markers[0].tick, doc.markers[0].name.as_str()), (16 * beats, "Chorus"));
    assert_eq!((doc.tempo_at(0), doc.tempo_at(16 * beats)), (110.0, 140.0));
    assert_eq!(doc.bar_at(24 * beats).time_signature, (3, 4));
    assert_eq!(doc.time_signature, (4, 4));

    assert_eq!(studio.app.undo_label(), Some("Add a change of time signature"));
    let undone = undo_everything(&mut studio);
    assert_eq!(undone.len(), 23, "every step since the project was new: {undone:?}");
    assert!(studio.app.doc().lanes.is_empty());
}

#[test]
fn a_project_from_before_there_was_a_song_opens_with_an_empty_one() {
    let studio = opened_from_the_corpus(3);
    let doc = studio.app.doc();
    assert!(doc.lanes.is_empty() && doc.markers.is_empty() && doc.changes.is_empty());
    assert_eq!((doc.loop_region, doc.time_signature), (None, (4, 4)));
}

#[test]
fn a_project_saved_in_format_3_opens_with_its_history() {
    let mut studio = opened_from_the_corpus(3);
    assert_eq!(studio.app.doc().modules.len(), 3);
    assert_eq!(studio.app.undo_label(), Some("Enter effect"), "the last thing that was done");
    let undone = undo_everything(&mut studio);
    assert_eq!(undone.last().map(String::as_str), Some("Add Sample player"), "the first thing that was done");
    assert_eq!((studio.app.doc().modules.len(), studio.app.doc().tempo), (1, 120.0), "as a new project is");
}

/// A session that has opened a copy of the project that the last version with a Random
/// modulator saved (format 23). What it holds is told in the tests of `noot-storage`: a
/// Random modulator called Wobble moves the cutoff of a synth called Lead.
fn opened_with_a_random_modulator() -> Studio {
    let mut studio = Studio::new();
    let copy = studio.folder.join("old.noot");
    let saved = Path::new(env!("CARGO_MANIFEST_DIR")).join("../noot-storage/tests/corpus/format-23-random.noot");
    std::fs::copy(saved, &copy).unwrap();
    studio.run(Action::Open(copy));
    studio.app.wait();
    assert_eq!(studio.app.dialog, None);
    studio
}

#[test]
fn a_random_modulator_in_an_older_project_is_an_lfo_that_still_moves_what_it_moved() {
    let mut studio = opened_with_a_random_modulator();
    let doc = studio.app.doc().clone();
    let named = |name: &str| doc.modules.iter().find(|m| m.name == name).unwrap();
    let (wobble, lead) = (named("Wobble"), named("Lead"));
    assert_eq!(wobble.kind, "noot.lfo");
    assert_eq!((wobble.params[lfo::SHAPE], wobble.params[lfo::CYCLE]), (lfo::RANDOM as f32, 200.0));
    assert_eq!((wobble.params[lfo::SMOOTH], wobble.params[lfo::DEPTH]), (0.25, 0.8));
    let moves: Vec<(String, String)> =
        studio.app.moves(wobble.id).into_iter().map(|(_, what, how)| (what, how)).collect();
    assert_eq!(moves, [("Lead cutoff".to_string(), "500 Hz to 4.00 kHz".to_string())]);

    // It chooses anew five times a second: the cutoff is somewhere else each time.
    studio.settle();
    let mut cutoffs = Vec::new();
    for _ in 0..5 {
        studio.sound(RATE / 5);
        cutoffs.push(studio.app.moved(lead.id, synth::CUTOFF).expect("the cutoff is moved"));
    }
    assert!(cutoffs.iter().all(|cutoff| (500.0..=4000.0).contains(cutoff)), "{cutoffs:?}");
    assert!(cutoffs.windows(2).all(|pair| pair[0] != pair[1]), "{cutoffs:?}");
}

#[test]
fn the_history_of_a_project_with_a_random_modulator_is_undone_step_by_step_and_saved_up_to_date() {
    let mut studio = opened_with_a_random_modulator();
    assert_eq!(studio.app.undo_label(), Some("Draw the line for LFO cycle"));
    assert_eq!(studio.app.status, "", "all of the history could be used");

    // Each step holds the whole of what it changed, and said "noot.random" of the modulator.
    // Saved, every step is written again as it is now.
    let file = studio.folder.join("old.noot");
    studio.run(Action::Save);
    studio.app.wait();
    let steps = noot_storage::history(&file);
    assert_eq!(steps.len(), 29);
    assert!(steps.iter().all(|step| !step.contains("noot.random")));

    studio.run(Action::Open(file));
    studio.app.wait();
    let undone = undo_everything(&mut studio);
    assert_eq!(undone.len(), 29, "every step since the project was new: {undone:?}");
    assert_eq!(studio.app.doc().modules.len(), 1);
}

/// A session that has opened a copy of the project that the last version with a Timpani
/// module saved (format 45). What it holds is told in the tests of `noot-storage`: a Timpani
/// called Kettle, an LFO called Swell that moves its volume and the mix of a synth, and a
/// pattern with one note.
fn opened_with_a_timpani() -> Studio {
    let mut studio = Studio::new();
    let copy = studio.folder.join("old.noot");
    let saved = Path::new(env!("CARGO_MANIFEST_DIR")).join("../noot-storage/tests/corpus/format-45-timpani.noot");
    std::fs::copy(saved, &copy).unwrap();
    studio.run(Action::Open(copy));
    studio.app.wait();
    assert_eq!(studio.app.dialog, None);
    studio
}

#[test]
fn a_timpani_module_in_an_older_project_is_tuned_percussion_that_plays_kettledrums() {
    let mut studio = opened_with_a_timpani();
    let doc = studio.app.doc().clone();
    let named = |name: &str| doc.modules.iter().find(|m| m.name == name).unwrap();
    let (kettle, swell) = (named("Kettle"), named("Swell"));
    assert_eq!(kettle.kind, "noot.bars");
    assert_eq!((kettle.params[bars::TYPE], kettle.params[bars::TUBE]), (bars::TIMPANI, 0.5));
    assert_eq!((kettle.params[bars::MALLET], kettle.params[bars::AT], kettle.params[bars::RING]), (0.9, 0.6, 2.0));
    assert_eq!((kettle.params[bars::KEY_UP], kettle.params[bars::VOLUME]), (bars::DAMPS, -6.0));
    assert_eq!(kettle.small, [bars::MALLET, bars::AT, bars::RING, bars::KEY_UP]);
    let moves: Vec<String> = studio.app.moves(swell.id).into_iter().map(|(_, what, _)| what).collect();
    assert_eq!(moves, ["Kettle volume", "Lead mix"]);
    assert_eq!(studio.app.moved_by(kettle.id, bars::VOLUME).as_deref(), Some("Moved by Swell"));
    let automation = Some("Moved by its automation track in the song");
    assert_eq!(studio.app.moved_by(kettle.id, bars::RING).as_deref(), automation);

    // Its pattern has one note, at the start of the song.
    studio.settle();
    assert!(peak(&studio.sound(RATE / 2)) == 0.0);
    studio.run(Action::Play);
    assert!(peak(&studio.sound(RATE / 2)) > 0.01, "the kettledrum is heard");
}

#[test]
fn the_history_of_a_project_with_a_timpani_module_is_undone_step_by_step_and_saved_up_to_date() {
    let mut studio = opened_with_a_timpani();
    assert_eq!(studio.app.undo_label(), Some("Delete Gone"));
    assert_eq!(studio.app.status, "", "all of the history could be used");

    // Each step holds the whole of what it changed, and said "noot.timpani" of the module.
    // Saved, every step is written again as it is now.
    let file = studio.folder.join("old.noot");
    studio.run(Action::Save);
    studio.app.wait();
    let steps = noot_storage::history(&file);
    assert_eq!(steps.len(), 37);
    assert!(steps.iter().all(|step| !step.contains("noot.timpani")));

    studio.run(Action::Open(file));
    studio.app.wait();
    // The Timpani that was deleted comes back as tuned percussion, with the tag on its volume.
    studio.run(Action::Undo);
    let gone = studio.app.doc().modules.iter().find(|module| module.name == "Gone").unwrap().clone();
    assert_eq!((gone.kind.as_str(), gone.params[bars::TYPE]), ("noot.bars", bars::TIMPANI));
    assert!(studio.app.doc().tagged.contains(&ParamRef { module: gone.id, param: bars::VOLUME }));
    let undone = undo_everything(&mut studio);
    assert_eq!(undone.len(), 36, "every other step since the project was new: {undone:?}");
    assert_eq!(studio.app.doc().modules.len(), 1);
}

#[test]
fn a_project_saved_in_format_24_opens_with_its_lfo_of_the_random_shape() {
    let studio = opened_from_the_corpus(24);
    let doc = studio.app.doc();
    let random =
        |m: &&std::sync::Arc<noot_doc::Module>| m.kind == "noot.lfo" && m.params[lfo::SHAPE] == lfo::RANDOM as f32;
    let chance = doc.modules.iter().find(random).expect("an LFO with the random shape");
    assert_eq!((chance.params[lfo::SMOOTH], chance.params[lfo::WIDTH]), (0.5, 0.5));
}

#[test]
fn a_project_saved_in_format_25_opens_with_its_plate_reverb_and_its_tape_delay() {
    let studio = opened_from_the_corpus(25);
    let doc = studio.app.doc();
    let of_kind = |kind: &str| doc.modules.iter().find(|m| m.kind == kind).unwrap();
    assert_eq!(of_kind("noot.reverb").params[reverb::TYPE], reverb::PLATE as f32);
    assert_eq!(of_kind("noot.reverb").params[reverb::CHARACTER], 0.5);
    assert_eq!(of_kind("noot.delay").params[delay::TAPE], 1.0);
}

#[test]
fn a_project_saved_in_format_26_opens_with_its_group_kept_open() {
    // Up to format 25 a group said whether it was open. That is not read: such a group is
    // one box unless it is selected.
    assert!(!opened_from_the_corpus(25).app.doc().groups[0].kept_open);
    assert!(opened_from_the_corpus(26).app.doc().groups[0].kept_open);
}

#[test]
fn a_project_saved_in_format_27_opens_with_the_instrument_of_its_sf2_player() {
    let mut studio = opened_from_the_corpus(27);
    let player = studio.app.doc().modules.iter().find(|m| m.kind == SF2_PLAYER).unwrap().clone();
    let instrument = player.samples[0].clone().unwrap();
    assert_eq!((instrument.name.as_str(), instrument.file.as_str()), ("Quiet tone", "Tiny.sf2"));
    assert_eq!(instrument.zones.len(), 2 * noot_module_api::zone::FIELDS, "the keys that play each of its two sounds");

    // The SoundFont file is not here. The sound of the instrument is in the project.
    studio.run(Action::Select(Selected::Module(player.id)));
    studio.settle();
    studio.live.key(9, true);
    let heard = studio.sound(RATE / 2);
    let cycles = heard.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    assert!(cycles.abs_diff(220) <= 1 && peak(&heard) > 0.02, "the A at 440 Hz: {cycles} cycles in half a second");
}

#[test]
fn a_project_saved_in_format_28_opens_with_its_group_that_plays_its_sources_together() {
    // Up to format 27 a group did not say: each of its sources is played by its own patterns.
    let before = opened_from_the_corpus(27);
    assert!(before.app.doc().modules.iter().all(|module| module.plays == Plays::Own));

    let studio = opened_from_the_corpus(28);
    let doc = studio.app.doc();
    let pad = doc.groups.iter().find(|group| group.name == "Pad").unwrap();
    let kinds: Vec<&str> = doc.members(pad.id).map(|module| module.kind.as_str()).collect();
    assert_eq!(kinds, [SF2_PLAYER, "noot.sine"]);
    // The other plays the part of the first of them.
    let (keys, sine) = (doc.members(pad.id).next().unwrap().id, doc.members(pad.id).nth(1).unwrap().id);
    assert_eq!((doc.part_of(keys), doc.part_of(sine)), (Some(keys), Some(keys)));
    assert_eq!(doc.lane_group(sine), Some(pad.id), "and the group has one lane");
}

#[test]
fn a_project_saved_in_format_29_opens_with_the_words_its_vocalnoot_sings() {
    // Up to format 28 no module had words to sing.
    let before = opened_from_the_corpus(28);
    assert!(before.app.doc().said.is_empty() && before.app.doc().modules.iter().all(|m| m.text.is_empty()));

    let studio = opened_from_the_corpus(29);
    let doc = studio.app.doc();
    let singer = doc.modules.iter().find(|module| module.kind == "noot.vocal").unwrap();
    assert_eq!(singer.text, ["Ooh(Aah)", "", "My[C4:2] name[G4:2] is Miku"]);
    assert_eq!(singer.sings, [0, 2], "its second track sings the third slot");
    assert_eq!(doc.said.get("miku").map(String::as_str), Some("m ee - k oo"));
    // The name is read the way it was put right.
    let name = studio.app.sung(singer, 2).words.last().unwrap().clone();
    assert_eq!(noot_sung::spelled_out(&name.syllables), "m ee - k oo");
}

#[test]
fn a_project_saved_in_format_30_opens_with_the_slots_that_are_sung_a_syllable_for_each_note() {
    let singer = |studio: &Studio| {
        let doc = studio.app.doc();
        doc.modules.iter().find(|module| module.kind == "noot.vocal").unwrap().clone()
    };
    // In format 29 every slot was sung as a line, and VocalNoot had no switch yet for
    // what a track does after the last syllable: it starts again.
    let before = opened_from_the_corpus(29);
    assert!(singer(&before).by_note.is_empty());
    assert_eq!(singer(&before).params[noot_modules::vocal::AFTER], noot_modules::vocal::AGAIN);

    let studio = opened_from_the_corpus(30);
    assert_eq!(singer(&studio).by_note, [0]);
    assert_eq!(singer(&studio).params[noot_modules::vocal::AFTER], noot_modules::vocal::STOP);
}

#[test]
fn a_project_saved_in_format_31_opens_with_its_organ_its_chip_synth_its_noise_and_its_ten_drums() {
    use noot_modules::{chip, drums, noise, organ};
    let studio = opened_from_the_corpus(31);
    let of_kind = |kind: &str| studio.app.doc().modules.iter().find(|module| module.kind == kind).unwrap().clone();
    let keys = of_kind("noot.organ");
    assert_eq!((keys.params[3], keys.params[organ::SPEAKER]), (6.0, organ::FAST));
    assert_eq!(of_kind("noot.chip").params[chip::ROUGH], chip::ROUGHLY);
    assert_eq!(of_kind("noot.noise").params[noise::SOUNDS], noise::ALWAYS);
    let kit = of_kind("noot.drums");
    assert_eq!((kit.params[drums::TOM_PITCH], kit.params[drums::KIT]), (140.0, drums::TEN_DRUMS));
}

#[test]
fn a_project_saved_in_format_32_opens_with_its_wavetable_synth_and_the_sample_its_table_is_cut_from() {
    use noot_modules::wavetable;
    let studio = opened_from_the_corpus(32);
    let synth = studio.app.doc().modules.iter().find(|module| module.kind == "noot.wavetable").unwrap();
    assert_eq!(synth.params[wavetable::TABLE], wavetable::FROM_SAMPLE as f32);
    assert_eq!(synth.params[wavetable::POSITION], 0.25);
    assert_eq!(synth.samples[0].as_ref().unwrap().name, "waves.wav");
    assert_eq!(studio.app.sample(synth.id, 0).unwrap().frames(), 3 * 2048, "three shapes of 2048 frames");
}

#[test]
fn a_project_saved_in_format_33_opens_with_its_long_file_player_and_says_that_the_file_is_not_there() {
    let studio = opened_from_the_corpus(33);
    let player = studio.app.doc().modules.iter().find(|module| module.kind == "noot.file").unwrap();
    let slot = player.samples[0].as_ref().unwrap();
    assert_eq!(slot.name, "a take that was not kept.wav");
    assert!(slot.file.ends_with("a take that was not kept.wav"), "the project keeps where the file was");
    // Its block is as long as the file was: two seconds from the start of the song.
    let lane = studio.app.doc().lanes.iter().find(|lane| lane.module == player.id).unwrap();
    assert!((studio.app.seconds_at(lane.blocks[0].end()) - 2.0).abs() < 1e-6);
    // The file was not kept with the corpus. The project opens, and says that it is missing.
    assert!(studio.app.long_file(player.id).is_none() && studio.app.long_file_problem(player.id).is_some());
    assert!(studio.app.status.starts_with("a take that was not kept.wav was not found"), "{}", studio.app.status);
}

#[test]
fn a_project_saved_in_format_34_opens_with_its_fitted_pattern_and_the_block_that_starts_it_again_on_the_bar() {
    let studio = opened_from_the_corpus(34);
    let doc = studio.app.doc();
    let chip = doc.modules.iter().find(|module| module.kind == "noot.chip").unwrap();
    let block = doc.lanes.iter().find(|lane| lane.module == chip.id).unwrap().blocks[0];
    let pattern = doc.pattern(block.pattern).unwrap();
    let beats = noot_core::TICKS_PER_BEAT;
    // Three beats of the pattern, two to each beat of the song: a beat and a half.
    assert_eq!((pattern.fit, pattern.length()), (Some((2, 1)), 3 * beats / 2));
    // Its block is two bars long, and plays the pattern from its start in each of them.
    assert_eq!(block.restart, 1);
    assert_eq!(doc.runs(&block), [(0, 4 * beats, 0), (4 * beats, 8 * beats, 4 * beats - 3 * (3 * beats / 2))]);
}

#[test]
fn a_project_from_before_format_34_has_no_fitted_pattern_and_no_block_that_starts_again_on_the_bar() {
    let studio = opened_from_the_corpus(33);
    let doc = studio.app.doc();
    assert!(doc.patterns.iter().all(|pattern| pattern.fit.is_none()));
    assert!(doc.lanes.iter().flat_map(|lane| &lane.blocks).all(|block| block.restart == 0));
}

#[test]
fn a_project_saved_in_format_35_opens_with_its_modulators_and_its_chord_generator() {
    use noot_modules::{chord, curve, envelope, follower, maths, midi_cc, note_value, steps};
    let studio = opened_from_the_corpus(35);
    let doc = studio.app.doc();
    let of_kind = |kind: &str| doc.modules.iter().rfind(|module| module.kind == kind).unwrap();
    let set = [
        ("noot.envelope", envelope::INVERSE, 1.0),
        ("noot.chord", chord::CHORD, chord::MINOR),
        ("noot.steps", steps::FIRST + 2, -0.5),
        ("noot.maths", maths::DOES, maths::MULTIPLY),
        ("noot.note_value", note_value::READS, note_value::VELOCITY),
        ("noot.midi_cc", midi_cc::VALUE, 0.75),
        ("noot.follower", follower::READS, follower::TONE as f32),
    ];
    for (kind, param, value) in set {
        assert_eq!(of_kind(kind).params[param], value, "{kind}");
    }
    let linked = |from: &str, to: &str, kind: LinkKind| {
        let ends = (of_kind(from).id, of_kind(to).id, kind);
        doc.links.iter().any(|link| (link.from, link.to, link.kind) == ends)
    };
    assert!(linked("noot.chip", "noot.envelope", LinkKind::Note) && linked("noot.chord", "noot.chip", LinkKind::Note));
    assert!(linked("noot.steps", "noot.maths", LinkKind::Control));
    let drawn = doc.pattern(of_kind("noot.curve").pattern.unwrap()).unwrap();
    assert_eq!(drawn.lines[0].param, curve::VALUE);
}

#[test]
fn a_project_saved_in_format_36_opens_with_the_patterns_of_its_group_and_whose_part_each_module_plays() {
    let studio = opened_from_the_corpus(36);
    let doc = studio.app.doc();
    let pad = doc.groups.iter().find(|group| group.name == "Pad").unwrap();
    let pattern = doc.pattern(pad.pattern.unwrap()).unwrap();
    assert_eq!((pattern.module, pattern.tracks[0].cells[&0].note), (pad.id, Note::On(60)));
    assert_eq!(studio.app.group_blocks(pad.id).iter().map(|block| block.pattern).collect::<Vec<_>>(), [pattern.id]);
    let players: Vec<&str> = doc.players(pad.id).map(|module| module.kind.as_str()).collect();
    assert_eq!(players, [SF2_PLAYER, "noot.sine"]);

    let of_kind = |kind: &str| doc.modules.iter().rfind(|module| module.kind == kind).unwrap();
    assert_eq!(doc.part_of(of_kind("noot.wavetable").id), Some(of_kind("noot.chip").id));
    assert_eq!(of_kind("noot.noise").plays, Plays::Nothing);
}

#[test]
fn a_project_saved_in_format_39_opens_with_the_fader_of_its_group_and_the_player_of_its_track() {
    let studio = opened_from_the_corpus(39);
    let doc = studio.app.doc();
    let pad = doc.groups.iter().find(|group| group.name == "Pad").unwrap();
    assert_eq!((pad.volume, pad.pan, pad.mute, pad.solo, pad.bypass), (-3.0, 0.25, false, true, false));
    let player = doc.pattern(pad.pattern.unwrap()).unwrap().tracks[0].player.unwrap();
    assert_eq!(doc.module(player).unwrap().kind, "noot.sine");
    let makeup = Some(Dynamics::Compressor { threshold: -12.0, ratio: 3.0, makeup: 4.5 });
    assert!(doc.links.iter().any(|link| link.dynamics == makeup));
}

#[test]
fn a_project_from_before_groups_had_outputs_gets_them_when_it_is_opened_in_a_step_that_can_be_undone() {
    let mut studio = opened_from_the_corpus(43);
    let doc = studio.app.doc().clone();
    assert!(doc.groups.len() > 1);
    assert!(doc.groups.iter().all(|group| doc.out_of(group.id).is_some()));
    // No sound leaves a group but from its output.
    let leaves_alone = |doc: &noot_doc::Document| {
        let sound = doc.links.iter().filter(|link| link.kind == LinkKind::Audio);
        sound.filter(|link| doc.link_refused(LinkKind::Audio, link.from, link.to).is_some()).count()
    };
    assert_eq!(leaves_alone(&doc), 0);

    // Undone, the project is as it is in the file.
    assert_eq!(studio.app.undo_label(), Some("Give each group its output"));
    studio.run(Action::Undo);
    let as_in_the_file = studio.app.doc();
    assert!(as_in_the_file.modules.iter().all(|module| module.kind != noot_app::GROUP_OUT));
    assert!(leaves_alone(as_in_the_file) > 0);
}

#[test]
fn a_project_saved_in_format_42_opens_with_the_breaths_of_its_vocalnoot_and_one_from_before_takes_none() {
    let singer = |format: u32| {
        let studio = opened_from_the_corpus(format);
        studio.app.doc().modules.iter().find(|module| module.kind == "noot.vocal").unwrap().clone()
    };
    // Up to format 41 a comma was a silent step, and it stays one.
    assert_eq!(singer(41).params[noot_modules::vocal::BREATHS], 0.0);
    let now = singer(42);
    assert_eq!((now.params[noot_modules::vocal::BREATHS], now.text[1].as_str()), (0.8, "La, la"));
}

#[test]
fn a_project_from_before_two_modules_had_other_names_opens_with_the_names_they_have_now() {
    for format in [39, 40] {
        let studio = opened_from_the_corpus(format);
        let name = |kind: &str| studio.app.doc().modules.iter().find(|m| m.kind == kind).unwrap().name.clone();
        assert_eq!((name("noot.vocalnoot"), name("noot.vocal")), ("AutoNoot".into(), "VocalNoot".into()), "{format}");
    }
}

#[test]
fn a_project_saved_in_format_43_opens_with_both_effects_of_a_row_and_the_slot_that_is_recorded_into() {
    let studio = opened_from_the_corpus(43);
    let doc = studio.app.doc();
    let lead = doc.modules.iter().find(|module| module.name == "Lead").unwrap();
    let pattern = doc.patterns.iter().find(|p| p.module == lead.id && p.base.is_none()).unwrap();
    let effects: Vec<Effect> = pattern.tracks[0].cells[&0].effects().collect();
    assert_eq!(pattern.more_effects, 1);
    assert_eq!(effects, [Effect { command: 'Q', value: 0x80 }, Effect { command: 'C', value: 0x30 }]);
    let recorder = doc.modules.iter().find(|module| module.kind == "noot.sample_recorder").unwrap();
    let player = doc.modules.iter().find(|module| module.kind == "noot.sampler").unwrap();
    assert_eq!(recorder.records_into, Some((player.id, 1)));
}

#[test]
fn a_project_saved_in_format_46_opens_with_its_kettledrums() {
    let studio = opened_from_the_corpus(46);
    let doc = studio.app.doc();
    let kettle = doc.modules.iter().find(|module| module.kind == "noot.bars").unwrap();
    assert_eq!((kettle.params[bars::TYPE], kettle.params[bars::TUBE]), (bars::TIMPANI, 0.75));
}

#[test]
fn a_project_saved_in_format_45_opens_with_its_automation_track() {
    let mut studio = opened_from_the_corpus(45);
    let doc = studio.app.doc().clone();
    let lead = doc.modules.iter().find(|module| module.name == "Lead").unwrap();
    let track = doc.automation_of(lead.id, synth::RESONANCE).expect("the track of the resonance");
    assert_eq!(track.line.points, [(0, 0.0), (16 * noot_core::TICKS_PER_BEAT, 0.5)]);
    assert_eq!(
        studio.app.moved_by(lead.id, synth::RESONANCE).as_deref(),
        Some("Moved by its automation track in the song")
    );
    // Undo takes the last corner back, as in the session that drew it.
    assert_eq!(studio.app.undo_label(), Some("Draw the automation track of Lead resonance"));
    studio.run(Action::Undo);
    assert_eq!(studio.app.doc().automation[0].line.points, [(0, 0.0)]);
}

#[test]
fn a_project_from_before_automation_tracks_opens_with_none() {
    assert!(opened_from_the_corpus(44).app.doc().automation.is_empty());
}

#[test]
fn a_project_saved_in_format_39_opens_with_its_recording_of_a_voice_and_what_was_done_to_its_notes() {
    let mut studio = opened_from_the_corpus(39);
    studio.settle();
    let module = studio.app.doc().modules.iter().find(|module| module.kind == "noot.vocalnoot").unwrap();
    let voice = studio.app.voice(module).unwrap();
    let [first, second] = &voice.notes().notes[..] else { panic!("one note, cut in two") };
    assert!((first.pitch - 57.0).abs() < 0.1 && first.end == 60 && second.start == 60);
    assert_eq!([0, 1].map(|n| voice.sung.by_hand[n].unwrap().pitch), [Some(60.0); 2]);
    let (end, keeps) = (voice.heard(60.0), voice.keeps(0, [1.0; 3]));
    assert!((end - 70.0).abs() < 1e-6 && keeps == [0.5, 1.0, 1.0], "{end} {keeps:?}");
}

#[test]
fn a_group_saved_before_format_39_does_nothing_to_its_sound_and_every_track_is_played_by_all() {
    let studio = opened_from_the_corpus(38);
    let doc = studio.app.doc();
    let pad = doc.groups.iter().find(|group| group.name == "Pad").unwrap();
    assert_eq!((pad.volume, pad.pan, pad.mute, pad.solo, pad.bypass), (0.0, 0.0, false, false, false));
    assert!(doc.patterns.iter().flat_map(|pattern| &pattern.tracks).all(|track| track.player.is_none()));
    let makeup = Some(Dynamics::Compressor { threshold: -12.0, ratio: 3.0, makeup: 0.0 });
    assert!(doc.links.iter().any(|link| link.dynamics == makeup));
}

#[test]
fn a_project_saved_in_format_47_opens_with_its_letters_and_the_switch_that_keeps_knobs() {
    let studio = opened_from_the_corpus(47);
    let doc = studio.app.doc();
    let lead = doc.modules.iter().find(|module| module.name == "Lead").unwrap().id;
    let sweep = &doc.letters[&'A'];
    let narrow = noot_doc::How::Range { min: 0.25, max: 0.75, curve: Curve::Log, inverse: true };
    assert_eq!((sweep.name.as_str(), sweep.moves.len()), ("Sweep", 1));
    assert_eq!(sweep.moves[0].target, noot_doc::ParamRef { module: lead, param: synth::CUTOFF });
    assert_eq!(sweep.moves[0].how, narrow);
    assert_eq!(doc.owners_of('A'), [lead]);
    assert_eq!(pattern_of_the_lead(&studio).letters[&'A'].get(&0), Some(&0x80));
    // The first wave of the synth is a switch, so its letter has a table of positions.
    let wave = &doc.letters[&'B'].moves[0];
    assert_eq!(wave.target, noot_doc::ParamRef { module: lead, param: synth::WAVE_1 });
    assert!(matches!(wave.how, noot_doc::How::Positions { default: 0, .. }), "{:?}", wave.how);
    assert!(doc.knobs_to_tracks);
}

#[test]
fn a_project_saved_in_format_48_opens_with_what_was_saved_to_a_slot_of_its_matrix() {
    use noot_modules::matrix;
    let studio = opened_from_the_corpus(48);
    let doc = studio.app.doc();
    let ways = doc.modules.iter().find(|module| module.kind == "noot.matrix").unwrap();
    assert_eq!(ways.params[matrix::LEVEL..matrix::LEVEL + 2], [100.0, 0.0], "the grid sends the loop one way");
    assert_eq!(ways.params[matrix::SLOT], 0.0, "and the grid is what plays");
    assert!(ways.saved[0].is_none() && ways.saved[1].is_none(), "the first two slots are empty");
    assert_eq!(ways.saved[2].as_ref().unwrap()[..2], [100.0, 40.0], "two ways are in the third slot");
}

#[test]
fn a_project_saved_in_format_49_opens_with_the_slots_of_its_beat_slicer_and_the_dry_way_of_its_effects_loop() {
    let studio = opened_from_the_corpus(49);
    let doc = studio.app.doc();
    let slicer = doc.modules.iter().find(|module| module.kind == "noot.slicer").unwrap();
    assert_eq!(slicer.samples.len(), slicer::SLOTS);
    assert!(slicer.samples[0].is_none(), "the first slot is empty");
    assert_eq!(slicer.samples[1].as_ref().unwrap().name, "breaks.wav");
    assert_eq!((slicer.params[slicer::SLOT], slicer.params[slicer::SYNC]), (1.0, 1.0));

    let around = doc.modules.iter().find(|module| module.kind == "noot.effects_loop").unwrap().id;
    let tone = doc.modules.iter().find(|module| module.name == "Dry tone").unwrap().id;
    let ports = |from: u64, to: u64| {
        let link = doc.links.iter().find(|link| (link.from, link.to) == (from, to)).unwrap();
        (link.from_port, link.to_port)
    };
    assert_eq!(ports(around, tone), (effects_loop::DRY_SEND, 0));
    assert_eq!(ports(tone, around), (0, effects_loop::DRY_RETURN));
}

#[test]
fn a_project_from_before_the_slots_of_a_matrix_opens_with_its_grid_and_nothing_saved() {
    use noot_modules::matrix;
    let studio = opened_from_the_corpus(47);
    let ways = studio.app.doc().modules.iter().find(|module| module.kind == "noot.matrix").unwrap().clone();
    assert_eq!(ways.params[matrix::LEVEL..matrix::LEVEL + 2], [100.0, 40.0]);
    assert!(ways.saved.is_empty() && studio.app.slot_now(ways.id).is_none());
}

#[test]
fn a_project_saved_in_format_38_opens_with_its_clip() {
    let studio = opened_from_the_corpus(38);
    let player = studio.app.doc().modules.iter().find(|module| module.kind == CLIP_PLAYER).unwrap();
    let clip = studio.app.clip(player.id, 1).unwrap();
    assert_eq!((clip.beats, clip.set), (3.0, true));
}

#[test]
fn a_project_saved_in_format_37_opens_with_its_launcher() {
    let studio = opened_from_the_corpus(37);
    let doc = studio.app.doc();
    let [scene] = &doc.launcher.scenes[..] else { panic!("one scene") };
    assert_eq!((scene.name.as_str(), doc.launcher.timing), ("Scene 1", Timing::Beat));
    assert!(scene.slots.iter().all(|(part, slot)| doc.pattern(slot.pattern).unwrap().module == *part));
    let follow = Some(FollowOn { after: 3, to: FollowTo::RandomVariation });
    assert_eq!(scene.slots.values().next().unwrap().follow, follow);
    let button = ControllerKind::Launch { scene: scene.id, part: None };
    assert!(doc.desks[0].controllers.iter().any(|controller| controller.kind == button));
}

#[test]
fn a_project_saved_in_format_37_opens_with_its_keys_split() {
    let studio = opened_from_the_corpus(37);
    let doc = studio.app.doc();
    let zones: Vec<_> = doc.keyboard.iter().map(|zone| (zone.low, zone.high, zone.up)).collect();
    assert_eq!(zones, [(60, 127, 12), (0, 59, 0)]);
    assert!(studio.app.keys_play_name().unwrap().starts_with("Lead + "), "{:?}", studio.app.keys_play_name());
    assert!(doc.desks[0].controllers.iter().any(|controller| controller.kind == ControllerKind::Play(None)));
}

#[test]
fn a_project_saved_in_format_37_opens_with_the_take_of_its_looper_and_the_ways_of_its_matrix() {
    use noot_modules::{looper, matrix};
    let mut studio = opened_from_the_corpus(37);
    let doc = studio.app.doc().clone();
    let of_kind = |kind: &str| doc.modules.iter().find(|module| module.kind == kind).unwrap();
    let (loops, ways) = (of_kind("noot.looper"), of_kind("noot.matrix"));
    let takes = studio.app.takes(loops.id, 0);
    assert_eq!(takes.len(), 1);
    assert!((takes[0].beats - 2.0).abs() < 0.001, "two beats: {}", takes[0].beats);
    assert_eq!(loops.samples[0].as_ref().unwrap().hash, takes[0].sample.hash);
    assert_eq!((loops.params[looper::BEATS], loops.params[looper::BACKWARDS]), (takes[0].beats, 1.0));
    assert_eq!(ways.params[matrix::LEVEL..matrix::LEVEL + 3], [100.0, 40.0, 0.0]);
    let kinds: Vec<_> = doc.desks[0].controllers.iter().map(|controller| controller.kind.clone()).collect();
    let last = [ControllerKind::Loops(loops.id), ControllerKind::Grid(ways.id), ControllerKind::Tempo];
    assert!(last.iter().all(|kind| kinds.contains(kind)));

    // The loop is there to be played.
    studio.settle();
    studio.run(Action::PressLoop { module: loops.id, slot: 0, button: noot_module_api::looper::PLAY });
    studio.settle();
    studio.app.tick();
    assert_eq!(studio.app.loop_now(loops.id, 0).unwrap().does, noot_module_api::looper::PLAYING);
}

/// What moves the settings of a project: its control links, each as (the kind of module it
/// leaves, the setting it goes to, how it moves it), and the letter columns of the pattern
/// of the synth called Lead, each as (the setting that its letter moves, its cells).
type Moving = (Vec<(String, usize, Option<Control>)>, Vec<(usize, Vec<(u32, u8)>)>);

fn what_moves_the_settings(studio: &Studio) -> Moving {
    let doc = studio.app.doc();
    let kind_of = |id| doc.module(id).unwrap().kind.clone();
    let links = doc.links.iter().filter(|link| link.kind == LinkKind::Control);
    let moved = |letter: &char| doc.letters[letter].moves[0].target.param;
    let columns = pattern_of_the_lead(studio).letters;
    (
        links.map(|link| (kind_of(link.from), link.to_port, link.control)).collect(),
        columns
            .iter()
            .map(|(letter, cells)| (moved(letter), cells.iter().map(|(row, value)| (*row, *value)).collect()))
            .collect(),
    )
}

#[test]
fn a_project_saved_in_format_10_opens_with_its_control_link_and_a_letter_for_its_parameter_column() {
    let studio = opened_from_the_corpus(10);
    let (links, columns) = what_moves_the_settings(&studio);
    let control = Control { min: 0.1, max: 0.6, multiplier: 0.5, curve: Curve::Exp };
    assert_eq!(links, [("noot.lfo".to_string(), delay::MIX, Some(control))]);
    // The column set the cutoff of the synth. Now the letter A moves the cutoff over its whole
    // range, and the pattern has a column of A with the cells of the old column.
    assert_eq!(columns, [(synth::CUTOFF, vec![(0, 0x80)])]);
    let doc = studio.app.doc();
    assert_eq!(doc.letters.keys().collect::<Vec<_>>(), [&'A']);
    assert_eq!(doc.letters[&'A'].moves[0].how, noot_doc::How::FULL);
    assert!(pattern_of_the_lead(&studio).columns.is_empty(), "no parameter column is left");
}

#[test]
fn a_project_saved_before_format_10_opens_with_nothing_but_the_knobs_setting_its_settings() {
    assert_eq!(what_moves_the_settings(&opened_from_the_corpus(9)), (vec![], vec![]));
}

/// The lines drawn in the patterns of the project, each with the kind of module it is for.
fn lines_drawn(studio: &Studio) -> Vec<(String, Line)> {
    let doc = studio.app.doc();
    let kind_of = |id| doc.module(id).unwrap().kind.clone();
    let lines = doc.patterns.iter().flat_map(|pattern| pattern.lines.iter().map(move |line| (pattern.module, line)));
    lines.map(|(module, line)| (kind_of(module), line.clone())).collect()
}

#[test]
fn a_project_saved_in_format_11_opens_with_the_line_drawn_in_the_pattern_of_its_lfo() {
    let beats = noot_core::TICKS_PER_BEAT;
    let falls_over_two_bars = Line { param: lfo::DEPTH, points: vec![(0, 1.0), (8 * beats, 0.25)] };
    assert_eq!(lines_drawn(&opened_from_the_corpus(11)), [("noot.lfo".to_string(), falls_over_two_bars)]);
}

#[test]
fn a_project_saved_before_format_11_opens_with_no_lines_in_its_patterns() {
    assert_eq!(lines_drawn(&opened_from_the_corpus(10)), []);
}

#[test]
fn a_project_saved_in_format_12_opens_with_its_tagged_settings_and_its_view_of_controllers() {
    let studio = opened_from_the_corpus(12);
    let doc = studio.app.doc();
    let tagged: Vec<String> = doc.tagged.iter().map(|tag| studio.app.setting_name(tag.module, tag.param)).collect();
    assert_eq!(tagged, ["Lead cutoff", "Delay mix"]);

    let [view] = &doc.desks[..] else { panic!("one view") };
    let laid_out: Vec<(&str, [f32; 2])> = view.controllers.iter().map(|c| (c.name.as_str(), c.pos)).collect();
    assert_eq!(view.name, "View 1");
    assert_eq!(laid_out, [("Lead cutoff", [20.0, 20.0]), ("Switch", [20.0, 201.0])]);
    let over_its_whole_range = Way { target: doc.tagged[0], from: 20.0, to: 20_000.0, curve: Curve::Linear };
    assert_eq!(view.controllers[0].kind, ControllerKind::Knob(over_its_whole_range));
}

/// The scenes of the project: the name of each, how many controllers it has a place for,
/// and how many seconds it takes to get there.
fn scenes(studio: &Studio) -> Vec<(String, usize, f32)> {
    let controllers = studio.app.doc().desks.iter().flat_map(|desk| &desk.controllers);
    let scene = |controller: &noot_doc::Controller| match &controller.kind {
        ControllerKind::Scene { places, fade } => Some((controller.name.clone(), places.len(), *fade)),
        _ => None,
    };
    controllers.filter_map(scene).collect()
}

#[test]
fn a_project_saved_in_format_13_opens_with_the_scene_of_its_view() {
    // The scene has where the knob and the switch stood, and fades in over two seconds.
    assert_eq!(scenes(&opened_from_the_corpus(13)), [("Scene 1".to_string(), 2, 2.0)]);
}

/// The moves recorded on the views of the project. For each column of each of their
/// patterns: the pattern and the controller by name, and the moves.
fn recorded_moves(studio: &Studio) -> Vec<(String, Vec<(u32, u8)>)> {
    let doc = studio.app.doc();
    let of_views = doc.patterns.iter().filter(|pattern| doc.desk(pattern.module).is_some());
    let columns = of_views.flat_map(|pattern| pattern.columns.iter().map(move |column| (pattern, column)));
    let moves = |(pattern, column): (&std::sync::Arc<noot_doc::Pattern>, &noot_doc::ParamColumn)| {
        let name = format!("{}: {}", pattern.name, studio.app.column_name(column));
        (name, column.cells.iter().map(|(row, cell)| (*row, *cell)).collect())
    };
    columns.map(moves).collect()
}

#[test]
fn a_project_saved_in_format_23_opens_with_a_sample_that_can_be_put_back_as_it_was_loaded() {
    let mut studio = opened_from_the_corpus(23);
    let kit = studio.app.doc().modules.iter().find(|m| m.kind == "noot.sampler").unwrap().id;
    studio.run(Action::EditSample { module: kit, slot: 0 });
    let level = |studio: &Studio| studio.app.sample_in_editor().unwrap().1.data[0];
    assert!((level(&studio) - 0.25).abs() < 0.01, "it was made 6 dB quieter: {}", level(&studio));
    studio.run(Action::ResetSample);
    assert!((level(&studio) - 0.5).abs() < 0.01, "as loud as it was loaded: {}", level(&studio));
    assert_eq!(studio.app.sample_in_editor().unwrap().0.slices, [800, 1600]);
}

#[test]
fn a_project_saved_before_format_23_opens_with_samples_that_are_taken_to_be_as_they_were_loaded() {
    let mut studio = opened_from_the_corpus(22);
    let kit = studio.app.doc().modules.iter().find(|m| m.kind == "noot.sampler").unwrap().id;
    assert_eq!(studio.app.doc().module(kit).unwrap().samples[0].as_ref().unwrap().original, "");
    studio.run(Action::EditSample { module: kit, slot: 0 });
    studio.run(Action::ResetSample);
    assert_eq!(studio.app.status, "The sample is as it was loaded");
}

#[test]
fn a_project_saved_in_format_22_opens_with_the_slice_markers_of_its_sample() {
    let studio = opened_from_the_corpus(22);
    let kit = studio.app.doc().modules.iter().find(|m| m.kind == "noot.sampler").unwrap();
    assert_eq!(kit.samples[0].as_ref().unwrap().slices, [800, 1600]);
}

#[test]
fn a_project_saved_before_format_22_opens_with_samples_that_are_all_one_slice() {
    let studio = opened_from_the_corpus(21);
    let slots = studio.app.doc().modules.iter().flat_map(|m| m.samples.iter().flatten());
    assert!(slots.clone().count() > 0 && slots.clone().all(|sample| sample.slices.is_empty()));
}

#[test]
fn a_project_saved_in_format_21_opens_with_its_group_as_it_was_left() {
    let studio = opened_from_the_corpus(21);
    let doc = studio.app.doc();
    let (band, lead) = (&doc.groups[0], doc.modules.iter().find(|m| m.name == "Lead").unwrap());
    assert_eq!((band.name.as_str(), band.kept_open, band.split), ("Band", false, true));
    assert_eq!(band.shown, [ParamRef { module: lead.id, param: 0 }]);
    assert_eq!(doc.members(band.id).count(), 2);
}

#[test]
fn a_project_saved_before_format_21_opens_with_no_groups() {
    let studio = opened_from_the_corpus(20);
    assert!(studio.app.doc().groups.is_empty());
    assert!(studio.app.doc().modules.iter().all(|module| module.group.is_none()));
}

#[test]
fn a_project_saved_in_format_20_opens_with_the_chance_and_the_condition_of_its_note() {
    let studio = opened_from_the_corpus(20);
    let variation = studio.app.doc().patterns.iter().find(|p| p.base.is_some()).expect("a variation");
    let sometimes = Cell {
        note: Note::On(67),
        chance: Some(50),
        condition: Some(Condition::Every { turn: 2, of: 4 }),
        over: over::NOTE | over::CHANCE | over::CONDITION,
        ..Cell::default()
    };
    assert_eq!(variation.tracks[0].cells[&4], sometimes);
}

#[test]
fn a_project_saved_before_format_20_opens_with_cells_that_always_play() {
    let studio = opened_from_the_corpus(19);
    let cells = studio.app.doc().patterns.iter().flat_map(|p| &p.tracks).flat_map(|t| t.cells.values());
    assert!(cells.into_iter().all(|cell| cell.chance.is_none() && cell.condition.is_none()));
}

#[test]
fn a_project_saved_in_format_19_opens_with_its_variation_following_the_pattern_it_is_of() {
    let studio = opened_from_the_corpus(19);
    let doc = studio.app.doc();
    let variation = doc.patterns.iter().find(|p| p.base.is_some()).expect("a variation");
    let lead = doc.pattern(variation.base.unwrap()).unwrap();
    assert_eq!(
        (studio.app.pattern_name(lead), studio.app.pattern_name(variation)),
        ("Pattern 1 #1".into(), "Pattern 1 #2".into())
    );

    // The first note is the note of the original with a volume of its own, and the note on
    // the second beat is its own. Nothing else of the original was saved with it.
    // Its volume was 20 of 7F in the file, which is 40 of FF.
    let first = variation.tracks[0].cells[&0];
    assert_eq!(first, Cell { volume: Some(0x40), over: over::VOLUME, ..lead.tracks[0].cells[&0] });
    assert_eq!(variation.tracks[0].cells[&4], Cell { note: Note::On(67), over: over::NOTE, ..Cell::default() });
    assert_eq!(studio.app.overwrites(variation), 2);
    assert_eq!((variation.rows, variation.swing, &variation.follow), (lead.rows, lead.swing, &lead.follow));

    let block = doc.lanes.iter().flat_map(|lane| &lane.blocks).find(|b| !b.order().is_empty()).expect("an order");
    assert_eq!((block.pattern, block.order()), (lead.id, &[1, 2][..]));
}

#[test]
fn a_project_saved_before_format_19_opens_with_no_variations_and_blocks_that_play_one_pattern() {
    let studio = opened_from_the_corpus(18);
    let doc = studio.app.doc();
    assert!(doc.patterns.iter().all(|p| p.base.is_none() && p.number == 0));
    assert!(doc.patterns.iter().flat_map(|p| &p.tracks).flat_map(|t| t.cells.values()).all(|cell| cell.over == 0));
    assert!(doc.lanes.iter().flat_map(|lane| &lane.blocks).all(|block| block.order().is_empty()));
}

#[test]
fn a_project_saved_in_format_18_opens_with_the_way_its_pattern_follows_the_chords() {
    let studio = opened_from_the_corpus(18);
    let doc = studio.app.doc();
    let lead = doc.patterns.iter().find(|p| p.follow.mode != FollowMode::Off).expect("a pattern that follows chords");
    let follow = &lead.follow;
    let reference = follow.reference.map(|(chord, key)| (chord.to_string(), key.name()));
    assert_eq!((follow.mode, follow.close), (FollowMode::Smart, true));
    assert_eq!(reference, Some(("Am7".to_string(), "A minor".to_string())), "the chord under where it first plays");
    let own: Vec<(String, u8, u8)> = follow.own.iter().map(|own| (own.under.to_string(), own.from, own.to)).collect();
    assert_eq!(own, [("F#/A#".to_string(), 4, 5)], "under the second chord, an E plays as an F");
    assert!(lead.tracks[0].cells[&0].pin, "its note is pinned");
}

#[test]
fn a_project_saved_before_format_18_opens_with_patterns_that_follow_no_chords_and_no_pinned_notes() {
    let studio = opened_from_the_corpus(17);
    let doc = studio.app.doc();
    assert!(doc.patterns.iter().all(|p| p.follow == Follow::default()));
    assert!(doc.patterns.iter().flat_map(|p| &p.tracks).flat_map(|t| t.cells.values()).all(|cell| !cell.pin));
}

#[test]
fn a_project_saved_in_format_17_opens_with_its_chord_progression() {
    let studio = opened_from_the_corpus(17);
    let bar = 4 * noot_core::TICKS_PER_BEAT;
    let saved: Vec<(&str, Vec<(String, i64)>)> = (studio.app.doc().progressions.iter())
        .map(|p| (&*p.name, p.chords.iter().map(|c| (c.chord.to_string(), c.length / bar)).collect()))
        .collect();
    assert_eq!(saved, [("Verse", vec![("Am".to_string(), 1), ("F6".to_string(), 1), ("G/B".to_string(), 1)])]);
}

#[test]
fn a_project_saved_before_format_17_opens_with_no_chord_progressions() {
    assert_eq!(opened_from_the_corpus(16).app.doc().progressions, []);
}

#[test]
fn a_project_saved_in_format_16_opens_with_its_key_its_chords_and_its_change_of_key() {
    let studio = opened_from_the_corpus(16);
    let doc = studio.app.doc();
    let beats = noot_core::TICKS_PER_BEAT;
    assert_eq!(doc.key.map(|key| key.name()).as_deref(), Some("A minor"));
    let chords: Vec<(i64, i64, String)> =
        doc.chords.iter().map(|c| (c.start / beats, c.length / beats, c.chord.to_string())).collect();
    // The change of key took the E over G# up a tone with it.
    assert_eq!(chords, [(0, 16, "Am7".to_string()), (16, 16, "F#/A#".to_string())]);
    let changes: Vec<(i64, String)> = doc.key_changes.iter().map(|c| (c.tick / beats, c.key.name())).collect();
    assert_eq!(changes, [(16, "B Dorian".to_string())]);
}

#[test]
fn a_project_saved_before_format_16_opens_with_no_key_and_no_chords() {
    let studio = opened_from_the_corpus(15);
    let doc = studio.app.doc();
    assert_eq!((doc.key, doc.chords.len(), doc.key_changes.len()), (None, 0, 0));
}

#[test]
fn a_project_saved_in_format_15_opens_with_the_midi_controls_that_were_learned() {
    let studio = opened_from_the_corpus(15);
    let learned = |link: &noot_doc::MidiLink| {
        let what = if matches!(link.target, MidiTarget::Controller { .. }) { "the knob" } else { "the setting" };
        (link.control, what, studio.app.midi_target_name(link.target))
    };
    let controls: Vec<(u8, &str, String)> = studio.app.doc().midi.iter().map(learned).collect();
    let cutoff = "Lead cutoff".to_string();
    assert_eq!(controls, [(20, "the knob", cutoff.clone()), (21, "the setting", cutoff)]);
}

#[test]
fn a_project_saved_before_format_15_opens_with_no_learned_controls() {
    assert!(opened_from_the_corpus(14).app.doc().midi.is_empty());
}

#[test]
fn a_project_saved_in_format_14_opens_with_the_moves_recorded_on_its_view() {
    let studio = opened_from_the_corpus(14);
    // At 110 beats a minute a second is nearly two beats, at 16 rows to the beat: row 29.
    // The knob was put three quarters of the way up, which is BF of FF.
    let moves = [("Moves 1: Lead cutoff".to_string(), vec![(29, 0xBF)]), ("Moves 1: Switch".to_string(), vec![])];
    assert_eq!(recorded_moves(&studio), moves);
    let doc = studio.app.doc();
    let lane = doc.lanes.iter().find(|lane| lane.module == doc.desks[0].id).expect("the view has a lane in the song");
    let beats = noot_core::TICKS_PER_BEAT;
    assert_eq!((lane.blocks[0].start, lane.blocks[0].length), (0, 4 * beats), "the first bar");
    assert_eq!(doc.pattern(lane.blocks[0].pattern).unwrap().rows, 64, "at 16 rows to the beat");
}

#[test]
fn a_project_saved_before_format_14_opens_with_no_recorded_moves() {
    let studio = opened_from_the_corpus(13);
    assert_eq!(recorded_moves(&studio), []);
    assert_eq!(studio.app.doc().lanes.len(), 1, "the lane of the lead");
}

#[test]
fn a_project_saved_before_format_13_opens_with_no_scenes() {
    assert_eq!(scenes(&opened_from_the_corpus(12)), []);
}

#[test]
fn a_project_saved_before_format_12_opens_with_no_tagged_settings_and_no_views() {
    let studio = opened_from_the_corpus(11);
    assert!(studio.app.doc().tagged.is_empty() && studio.app.doc().desks.is_empty());
}

#[test]
fn a_module_saved_before_its_kind_gained_a_setting_has_the_usual_value_for_it_and_it_can_be_set() {
    // The LFO of format 10 has three settings. The fourth, its phase, came later.
    let mut studio = opened_from_the_corpus(10);
    let lfo = studio.app.doc().modules.iter().find(|m| m.kind == "noot.lfo").unwrap().id;
    assert_eq!(studio.app.doc().module(lfo).unwrap().params.len(), 3);

    studio.run(Action::SetParam { module: lfo, param: lfo::PHASE, value: lfo::FREE as f32, done: true });
    assert_eq!(studio.app.doc().module(lfo).unwrap().params[lfo::PHASE], lfo::FREE as f32);
    studio.settle();
    assert_eq!(studio.app.status, "Change LFO phase");
}

/// The loop of the sample in the first slot of the sample player.
fn loop_of_the_kick(studio: &Studio) -> Option<(u32, u32)> {
    let kit = studio.app.doc().modules.iter().find(|m| m.kind == "noot.sampler").unwrap();
    kit.samples[0].as_ref().unwrap().loop_points
}

#[test]
fn a_project_saved_in_format_9_opens_with_the_loop_of_its_sample() {
    assert_eq!(loop_of_the_kick(&opened_from_the_corpus(9)), Some((600, 1800)));
}

#[test]
fn a_sample_saved_before_format_9_opens_with_no_loop_of_its_own() {
    assert_eq!(loop_of_the_kick(&opened_from_the_corpus(8)), None);
}

/// The pattern of the synth called Lead, which every corpus file from format 2 on has.
fn pattern_of_the_lead(studio: &Studio) -> Pattern {
    let doc = studio.app.doc();
    let lead = doc.modules.iter().find(|m| m.name == "Lead").unwrap();
    Pattern::clone(doc.patterns.iter().find(|p| p.module == lead.id).unwrap())
}

#[test]
fn a_project_saved_in_format_8_opens_with_every_column_of_its_cell_and_its_swing() {
    let studio = opened_from_the_corpus(8);
    let pattern = pattern_of_the_lead(&studio);
    let cell = pattern.tracks[0].cells[&0];
    assert_eq!((cell.pan, cell.delay, cell.tune), (Some(0x60), Some(0x20), Some(-15)));
    assert_eq!((pattern.swing, studio.app.doc().swing), (Some(16), 8));
}

#[test]
fn a_pattern_saved_before_format_8_opens_in_straight_time_with_nothing_in_the_new_columns() {
    let studio = opened_from_the_corpus(7);
    let pattern = pattern_of_the_lead(&studio);
    let cell = pattern.tracks[0].cells[&0];
    assert_eq!((cell.pan, cell.delay, cell.tune), (None, None, None));
    assert_eq!((pattern.swing, studio.app.doc().swing), (None, 0));
    assert_eq!(cell.effect, Some(Effect { command: 'Q', value: 0x80 }), "the delay it had as an effect is still one");
}

#[test]
fn a_project_saved_in_format_7_opens_with_the_fader_and_the_pan_of_its_module() {
    let mut studio = opened_from_the_corpus(7);
    let lead = |studio: &Studio| studio.app.doc().modules.iter().find(|m| m.name == "Lead").map(|m| (m.volume, m.pan));
    assert_eq!(lead(&studio), Some((-4.5, 0.4)));

    assert_eq!(studio.app.undo_label(), Some("Change module pan"));
    studio.keys(&["Ctrl+Z", "Ctrl+Z"]);
    assert_eq!(lead(&studio), Some((0.0, 0.0)), "as a module of format 6 opens");
}

#[test]
fn a_module_saved_before_format_7_opens_at_0_db_and_in_the_middle() {
    let studio = opened_from_the_corpus(6);
    for module in &studio.app.doc().modules {
        assert_eq!((module.volume, module.pan), (0.0, 0.0), "{}", module.name);
    }
}

#[test]
fn a_project_saved_in_format_6_opens_with_what_its_link_does_to_the_sound() {
    let mut studio = opened_from_the_corpus(6);
    let link = Link::clone(studio.app.doc().links.last().unwrap());
    assert_eq!((link.pan, link.muted), (-0.25, false));
    assert_eq!(link.gate, Some(Gate { level: -50.0, release: 200.0 }));
    assert_eq!(link.dynamics, Some(Dynamics::Compressor { threshold: -12.0, ratio: 3.0, makeup: 0.0 }));

    assert_eq!(studio.app.undo_label(), Some("Switch link compressor on"));
    studio.keys(&["Ctrl+Z", "Ctrl+Z", "Ctrl+Z"]);
    let plain = Link::clone(studio.app.doc().link(link.id).unwrap());
    assert_eq!((plain.pan, plain.gate, plain.dynamics), (0.0, None, None), "as a link of format 5 opens");
}

#[test]
fn a_link_saved_before_format_6_opens_in_the_middle_and_heard_with_no_gate_or_limiter() {
    let studio = opened_from_the_corpus(5);
    for link in &studio.app.doc().links {
        assert_eq!((link.pan, link.muted, link.gate, link.dynamics), (0.0, false, None, None));
    }
}

#[test]
fn a_project_saved_in_format_5_opens_with_its_delay_held_in_beats() {
    let mut studio = opened_from_the_corpus(5);
    let doc = studio.app.doc().clone();
    let delay = doc.modules.iter().find(|m| m.kind == "noot.delay").unwrap();
    assert_eq!(delay.beats.get(&0), Some(&0.5), "its time is half a beat");
    assert!(doc.links.iter().any(|l| l.from == doc.modules[2].id && l.to == delay.id), "the synth plays into it");

    assert_eq!(studio.app.undo_label(), Some("Change Delay time"));
    studio.keys(&["Ctrl+Z"]);
    let first_held = studio.app.doc().module(delay.id).unwrap().beats.get(&0).copied();
    assert_eq!(first_held, Some(2.0 / 3.0), "375 ms is nearest to two thirds of a beat at 110 beats a minute");
}
