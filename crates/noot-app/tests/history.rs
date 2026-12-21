//! The history of a project: its steps, snapshots, what they take up, dropping the old part
//! and a copy without any of it.

mod common;

use common::*;
use noot_app::{Action, Purpose, Tab, now};
use std::path::Path;
use std::time::Duration;

/// A project with three edits: a synth added, renamed to Lead, and the tempo set to 90.
fn three_edits() -> Studio {
    let mut studio = Studio::new();
    let synth = studio.add("noot.synth");
    studio.run(Action::RenameModule { id: synth, name: "Lead".into() });
    studio.run(Action::SetTempo { tempo: 90.0, done: true });
    studio
}

fn labels(studio: &Studio) -> Vec<String> {
    (0..studio.app.steps().0).map(|n| studio.app.step(n).unwrap().label.clone()).collect()
}

/// Takes a snapshot and gives back its id.
fn snapshot(studio: &mut Studio, name: &str) -> u64 {
    studio.run(Action::TakeSnapshot(name.into()));
    studio.app.snapshots().last().unwrap().id
}

fn names(studio: &Studio) -> Vec<(&str, usize)> {
    studio.app.snapshots().iter().map(|s| (s.name.as_str(), s.step)).collect()
}

fn save_and_come_back(studio: &mut Studio, file: &Path) {
    studio.run(Action::SaveAs(file.into()));
    studio.app.wait();
    studio.start_empty();
    studio.run(Action::Open(file.into()));
    studio.app.wait();
}

#[test]
fn the_history_lists_every_step_oldest_first_and_any_of_them_can_be_gone_to() {
    let mut studio = three_edits();
    let end = studio.app.doc().clone();
    assert_eq!(studio.app.steps(), (3, 3));
    assert_eq!(labels(&studio), ["Add Simple synth", "Rename Simple synth to Lead", "Change tempo"]);

    studio.run(Action::GoToStep(1));
    assert_eq!(studio.app.steps(), (3, 1), "two of the three are now there to be done again");
    assert_eq!(studio.app.status, "Went to the step: Add Simple synth");
    let doc = studio.app.doc();
    assert_eq!((doc.modules[1].name.as_str(), doc.tempo), ("Simple synth", 120.0));
    assert_eq!(labels(&studio).len(), 3, "the steps that were undone are still listed");

    studio.run(Action::GoToStep(3));
    assert_eq!(studio.app.doc(), &end);

    studio.run(Action::GoToStep(0));
    assert_eq!(studio.app.status, "Went to where the history starts");
    assert_eq!(studio.app.doc().modules.len(), 1);
    assert_eq!(studio.app.redo_label(), Some("Add Simple synth"));
}

#[test]
fn every_step_has_the_time_it_was_made() {
    let studio = three_edits();
    let made = studio.app.step(2).unwrap().at;
    assert!(now() - made < 60, "made {made}, and it is now {}", now());
}

#[test]
fn ages_and_sizes_are_shown_in_words() {
    use noot_app::{age, size_text};
    let now = 1_000_000;
    let ages = [5, 180, 7200, 90_000, 400_000].map(|ago| age(now, now - ago));
    assert_eq!(ages, ["just now", "3 min ago", "2 h ago", "1 day ago", "4 days ago"]);
    assert_eq!(age(now, 0), "", "a step from before times were kept");

    let sizes = [512, 2_100, 2_140_000, 148_000_000, 3_200_000_000].map(size_text);
    assert_eq!(sizes, ["512 bytes", "2.1 kB", "2.1 MB", "148 MB", "3.2 GB"]);
}

#[test]
fn a_snapshot_keeps_the_project_as_it_is_and_going_back_to_it_is_a_step_that_can_be_undone() {
    let mut studio = three_edits();
    let rough = snapshot(&mut studio, "Rough mix");
    assert_eq!(studio.app.status, "Took the snapshot Rough mix");
    assert_eq!(names(&studio), [("Rough mix", 3)], "it is after the third step");
    assert!(studio.app.dirty(), "the snapshot is not in the project file yet");
    let then = studio.app.doc().clone();

    let extra = studio.add("noot.sampler");
    studio.run(Action::SetTempo { tempo: 140.0, done: true });
    let changed = studio.app.doc().clone();

    studio.run(Action::GoToSnapshot(rough));
    assert_eq!((&studio.app.doc().modules, studio.app.doc().tempo), (&then.modules, 90.0));
    assert_eq!(studio.app.steps(), (6, 6), "nothing was thrown away to get there");
    assert_eq!(studio.app.undo_label(), Some("Go back to the snapshot Rough mix"));
    assert_ne!(studio.add("noot.synth"), extra, "an id is not used twice, whichever way the project went");

    studio.keys(&["Ctrl+Z", "Ctrl+Z"]);
    // All but the count of the ids that were given out: that one never goes back.
    let back = noot_doc::Document { next_id: changed.next_id, ..studio.app.doc().clone() };
    assert_eq!(back, changed, "undo takes the going back back");
}

#[test]
fn a_snapshot_with_no_name_is_numbered() {
    let mut studio = three_edits();
    snapshot(&mut studio, "  ");
    snapshot(&mut studio, "");
    assert_eq!(names(&studio), [("Snapshot 1", 3), ("Snapshot 2", 3)]);
}

#[test]
fn a_snapshot_is_renamed_and_is_deleted_only_after_asking() {
    let mut studio = three_edits();
    let id = snapshot(&mut studio, "Rough mix");
    studio.run(Action::RenameSnapshot { id, name: "Before the chorus".into() });
    studio.run(Action::RenameSnapshot { id, name: " ".into() });
    assert_eq!(names(&studio), [("Before the chorus", 3)], "an empty name is not taken");

    studio.run(Action::DeleteSnapshot { id, sure: false });
    let dialog = studio.app.dialog.clone().expect("it asks first");
    assert_eq!(dialog.title, "Delete the snapshot Before the chorus?");
    assert_eq!(dialog.choices[0], ("Delete the snapshot".to_string(), Action::DeleteSnapshot { id, sure: true }));
    assert_eq!(names(&studio).len(), 1);

    studio.run(dialog.choices[0].1.clone());
    assert!(studio.app.dialog.is_none() && studio.app.snapshots().is_empty());
    assert_eq!(studio.app.status, "Deleted the snapshot Before the chorus");
    assert_eq!(studio.app.steps(), (3, 3), "the steps of the history are left alone");
}

#[test]
fn a_snapshot_whose_steps_were_undone_and_replaced_moves_to_where_the_history_forked() {
    let mut studio = three_edits();
    let id = snapshot(&mut studio, "At 90");
    studio.keys(&["Ctrl+Z", "Ctrl+Z"]);
    assert_eq!(names(&studio), [("At 90", 3)], "it is among the steps that can be done again");

    studio.run(Action::SetTempo { tempo: 100.0, done: true });
    assert_eq!(names(&studio), [("At 90", 1)], "those steps are gone, the snapshot is not");
    studio.run(Action::GoToSnapshot(id));
    let doc = studio.app.doc();
    assert_eq!((doc.modules[1].name.as_str(), doc.tempo), ("Lead", 90.0), "and it is still the project as it was");
}

#[test]
fn no_id_is_given_out_twice_when_going_back_to_a_snapshot_is_undone_and_done_again() {
    let mut studio = three_edits();
    let id = snapshot(&mut studio, "At 90");
    studio.run(Action::GoToSnapshot(id));
    let first = studio.add("noot.synth");
    // Back to before the snapshot was gone to, and forward again past the new module.
    studio.keys(&["Ctrl+Z", "Ctrl+Z", "Ctrl+Shift+Z", "Ctrl+Shift+Z"]);
    assert!(studio.app.doc().module(first).is_some());
    let second = studio.add("noot.synth");
    assert_ne!(first, second);
    assert_eq!(studio.app.doc().modules.iter().filter(|m| m.id == first || m.id == second).count(), 2);
}

#[test]
fn snapshots_are_saved_with_the_project_and_come_back_with_it() {
    let mut studio = three_edits();
    let id = snapshot(&mut studio, "Rough mix");
    studio.run(Action::SetTempo { tempo: 140.0, done: true });
    let file = studio.folder.join("Song.noot");
    save_and_come_back(&mut studio, &file);
    assert!(!studio.app.dirty());
    assert_eq!(names(&studio), [("Rough mix", 3)]);

    studio.run(Action::GoToSnapshot(id));
    assert_eq!(studio.app.doc().tempo, 90.0);
}

#[test]
fn autosave_and_recovery_keep_the_snapshots() {
    let mut studio = three_edits();
    let file = studio.folder.join("Song.noot");
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();
    snapshot(&mut studio, "After the save");
    studio.app.autosave_every = Duration::ZERO;
    studio.app.tick();
    studio.app.wait();
    let side = studio.folder.join("Song.noot.autosave");
    assert!(side.exists());
    drop(studio.app);

    // The next session, after the crash.
    let mut next = Studio::in_folder(studio.folder.clone());
    next.run(Action::Open(file));
    next.app.wait();
    assert!(next.app.snapshots().is_empty(), "the project as it was saved has none");
    next.run(Action::Recover(side));
    next.app.wait();
    assert_eq!(names(&next), [("After the save", 3)]);
}

/// A sample player whose sample was loaded and then taken out of its slot again, so that
/// only the history needs it. Then the tempo was changed.
fn with_a_sample_only_the_history_needs() -> (Studio, u64) {
    let mut studio = Studio::new();
    let kit = studio.add_wired("noot.sampler");
    let kick = studio.wav("kick.wav", 0.5, 24_000);
    studio.run(Action::LoadSample { module: kit, slot: 0, path: kick });
    studio.app.wait();
    studio.run(Action::AddPattern(kit));
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.run(Action::EnterNote(0));
    studio.run(Action::ClearSample { module: kit, slot: 0 });
    studio.run(Action::SetTempo { tempo: 90.0, done: true });
    (studio, kit)
}

/// The file of the sample is 24 000 numbers of 4 bytes each, and a short header.
const KICK: usize = 96_000;

fn plays_the_sample(studio: &mut Studio) -> bool {
    studio.settle();
    studio.run(Action::Play);
    let sound = studio.sound(BEAT);
    studio.run(Action::Stop);
    sound[200].abs() > 0.1
}

#[test]
fn the_history_screen_shows_what_the_history_and_each_snapshot_take_up() {
    let (mut studio, _) = with_a_sample_only_the_history_needs();
    assert_eq!(studio.app.history_sizes(), None, "nothing is worked out while the screen is shut");
    studio.keys(&["Ctrl+Shift+H"]);
    assert!(studio.app.view.history.open);
    let sizes = studio.app.history_sizes().unwrap().clone();
    assert!(sizes.history > KICK, "the sample is kept so that taking it out can be undone: {sizes:?}");
    assert!(sizes.project > sizes.history && sizes.project < 2 * KICK, "{sizes:?}");
    assert_eq!(sizes.dropping, None, "no snapshot is chosen to drop the history before");

    let id = snapshot(&mut studio, "Without the kick");
    let sizes = studio.app.history_sizes().unwrap().clone();
    let (_, holds) = sizes.snapshots[0];
    assert_eq!(sizes.snapshots[0].0, id);
    assert!(holds > 100 && holds < KICK, "a snapshot is the project written out, and what only it needs: {holds}");

    studio.run(Action::ShowHistory(false));
    assert_eq!(studio.app.history_sizes(), None);
}

#[test]
fn what_dropping_the_history_would_free_is_shown_before_anything_is_dropped() {
    let (mut studio, _) = with_a_sample_only_the_history_needs();
    let id = snapshot(&mut studio, "Without the kick");
    studio.run(Action::SetTempo { tempo: 100.0, done: true });
    studio.run(Action::ShowHistory(true));
    assert_eq!(studio.app.view.history.selected, Some(id), "a new snapshot is the one that is chosen");

    let sizes = studio.app.history_sizes().unwrap().clone();
    let dropping = sizes.dropping.clone().expect("the history before the chosen snapshot could be dropped");
    let steps = studio.app.steps().1;
    assert_eq!((dropping.steps, dropping.stays_steps, dropping.stays_snapshots), (steps - 1, 1, 1));
    assert!(dropping.samples > KICK && dropping.samples < KICK + 100, "the kick, which only those steps need");
    assert_eq!(dropping.frees, dropping.steps_size + dropping.samples);
    assert_eq!(dropping.project_after, sizes.project - dropping.frees);
    assert_eq!(dropping.history_after, sizes.history - dropping.frees);
    assert_eq!(studio.app.steps().1, steps, "nothing has been dropped by looking");
}

#[test]
fn dropping_the_history_before_a_snapshot_asks_first_then_frees_the_room_in_the_file() {
    let (mut studio, _) = with_a_sample_only_the_history_needs();
    let id = snapshot(&mut studio, "Without the kick");
    studio.run(Action::SetTempo { tempo: 100.0, done: true });
    let file = studio.folder.join("Song.noot");
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();
    let before = std::fs::metadata(&file).unwrap().len() as usize;
    assert_eq!(noot_storage::samples(&file).unwrap().0.len(), 1);
    let steps = studio.app.steps().1;

    studio.run(Action::DropHistory { before: id, sure: false });
    let dialog = studio.app.dialog.clone().expect("it asks first");
    assert_eq!(dialog.title, "Drop all history before Without the kick?");
    assert!(dialog.text.contains("This cannot be undone"), "{}", dialog.text);
    let sure = Action::DropHistory { before: id, sure: true };
    assert_eq!(dialog.choices[0], (format!("Drop {} steps", steps - 1), sure.clone()));
    assert_eq!(studio.app.steps().1, steps, "and nothing has gone yet");

    studio.run(sure);
    studio.app.wait();
    assert!(studio.app.dialog.is_none() && !studio.app.dirty(), "the project is saved at once");
    let after = std::fs::metadata(&file).unwrap().len() as usize;
    assert!(before - after > KICK, "the file went from {before} to {after} bytes");
    assert!(noot_storage::samples(&file).unwrap().0.is_empty(), "the sample that only those steps needed");

    assert_eq!(studio.app.steps(), (1, 1), "the step after the snapshot stays");
    assert_eq!(names(&studio), [("Without the kick", 0)], "the snapshot is where the history now starts");
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(studio.app.doc().tempo, 90.0);
    assert_eq!(studio.app.undo_label(), None, "undo steps back only as far as the snapshot");

    // What is left is what comes back when the project is opened again.
    studio.keys(&["Ctrl+Shift+Z"]);
    let doc = studio.app.doc().clone();
    studio.keys(&["Ctrl+S"]);
    studio.app.wait();
    studio.start_empty();
    studio.run(Action::Open(file));
    studio.app.wait();
    assert_eq!((studio.app.doc(), studio.app.steps()), (&doc, (1, 1)));
    assert_eq!(names(&studio), [("Without the kick", 0)]);
}

/// A snapshot from while the sample was in its slot, then one from after it was taken out.
fn with_an_older_snapshot() -> (Studio, u64, u64) {
    let mut studio = Studio::new();
    let kit = studio.add_wired("noot.sampler");
    let kick = studio.wav("kick.wav", 0.5, 24_000);
    studio.run(Action::LoadSample { module: kit, slot: 0, path: kick });
    studio.app.wait();
    studio.run(Action::AddPattern(kit));
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.run(Action::EnterNote(0));
    let older = snapshot(&mut studio, "With the kick");
    studio.run(Action::ClearSample { module: kit, slot: 0 });
    let newer = snapshot(&mut studio, "Without the kick");
    (studio, older, newer)
}

#[test]
fn an_older_snapshot_stays_when_the_history_is_dropped_and_keeps_what_it_needs() {
    let (mut studio, older, newer) = with_an_older_snapshot();
    studio.run(Action::ShowHistory(true));
    studio.run(Action::SelectSnapshot(Some(newer)));
    let kept = studio.app.history_sizes().unwrap().dropping.clone().unwrap();
    assert_eq!(kept.samples, 0, "the older snapshot still needs the kick");

    studio.run(Action::DropHistory { before: newer, sure: true });
    assert_eq!(names(&studio), [("With the kick", 0), ("Without the kick", 0)]);
    assert_eq!(studio.app.steps(), (0, 0));
    assert!(!plays_the_sample(&mut studio));
    studio.run(Action::GoToSnapshot(older));
    assert!(plays_the_sample(&mut studio), "it can still be gone back to, sample and all");
}

#[test]
fn an_older_snapshot_can_be_let_go_with_the_history_before_it() {
    let (mut studio, older, newer) = with_an_older_snapshot();
    studio.run(Action::ShowHistory(true));
    studio.run(Action::SelectSnapshot(Some(newer)));
    let kept = studio.app.history_sizes().unwrap().dropping.clone().unwrap();

    studio.run(Action::KeepSnapshot { id: older, keep: false });
    let let_go = studio.app.history_sizes().unwrap().dropping.clone().unwrap();
    assert!(let_go.frees > kept.frees + KICK, "with it goes the kick: {} and {}", let_go.frees, kept.frees);
    studio.run(Action::KeepSnapshot { id: older, keep: true });
    assert_eq!(studio.app.history_sizes().unwrap().dropping, Some(kept));

    studio.run(Action::KeepSnapshot { id: older, keep: false });
    studio.run(Action::DropHistory { before: newer, sure: false });
    let dialog = studio.app.dialog.clone().unwrap();
    assert!(dialog.text.contains("1 older snapshot goes with it"), "{}", dialog.text);
    studio.run(dialog.choices[0].1.clone());
    assert_eq!(names(&studio), [("Without the kick", 0)]);
    assert!(studio.app.dirty(), "a project with no file is not saved by this");
}

#[test]
fn a_copy_without_history_is_a_project_of_its_own_with_nothing_to_undo() {
    let (mut studio, _, _) = with_an_older_snapshot();
    let file = studio.folder.join("Song.noot");
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();
    let (doc, steps) = (studio.app.doc().clone(), studio.app.steps());

    // The name is asked for in the file list, and gets the ending of a project.
    studio.run(Action::Browse(Purpose::Copy));
    studio.run(Action::PickerChoose(studio.folder.join("Song to send")));
    studio.app.wait();
    let copy = studio.folder.join("Song to send.noot");
    assert_eq!(studio.app.status, "Saved a copy without history as Song to send.noot");
    assert_eq!((studio.app.file(), studio.app.steps()), (Some(file.as_path()), steps), "this project is as it was");

    let mut other = Studio::in_folder(studio.folder.clone());
    other.run(Action::Open(copy));
    other.app.wait();
    assert_eq!(other.app.doc(), &doc);
    assert_eq!((other.app.steps(), other.app.undo_label()), ((0, 0), None));
    assert_eq!(names(&other), [("With the kick", 0), ("Without the kick", 0)], "the snapshots went along");
    let older = other.app.snapshots()[0].id;
    other.run(Action::GoToSnapshot(older));
    other.run(Action::ShowTab(Tab::Pattern));
    assert!(plays_the_sample(&mut other), "with the samples they need");
}

#[test]
fn a_copy_can_leave_the_snapshots_out_too_and_then_has_only_what_the_project_uses_now() {
    let (mut studio, _, _) = with_an_older_snapshot();
    studio.run(Action::SetCopySnapshots(false));
    let copy = studio.folder.join("Bare.noot");
    studio.run(Action::SaveCopy(copy.clone()));
    studio.app.wait();
    assert!(noot_storage::snapshots(&copy).is_empty());
    assert!(noot_storage::samples(&copy).unwrap().0.is_empty(), "the kick is in no slot now");
    assert!(noot_storage::history(&copy).is_empty());
    assert_eq!(studio.app.snapshots().len(), 2, "this project keeps its own");
}

#[test]
fn a_copy_does_not_replace_a_file_without_asking_and_is_never_the_project_itself() {
    let mut studio = three_edits();
    let file = studio.folder.join("Song.noot");
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();
    let other = studio.folder.join("Other.noot");
    std::fs::write(&other, "something else").unwrap();

    studio.run(Action::Browse(Purpose::Copy));
    studio.run(Action::PickerChoose(other.clone()));
    let dialog = studio.app.dialog.clone().expect("it asks first");
    assert_eq!(dialog.title, "Other.noot is already there");
    assert_eq!(dialog.choices[0], ("Replace it".to_string(), Action::SaveCopy(other.clone())));
    assert_eq!(std::fs::read(&other).unwrap(), b"something else");

    studio.run(Action::SaveCopy(file));
    assert_eq!(studio.app.status, "A copy needs a name of its own");
    assert_eq!(studio.app.steps(), (3, 3));
}
