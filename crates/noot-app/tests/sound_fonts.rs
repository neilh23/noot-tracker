//! The SF2 player: an instrument out of a SoundFont file is loaded, chosen, heard, saved
//! and opened again. The file the tests use is the one `sound_font::tiny` makes.

mod common;
#[path = "../../noot-storage/tests/common/sound_font.rs"]
mod sound_font;

use common::*;
use noot_app::{Action, CATEGORIES, ItemKind, Purpose, SF2_PLAYER, Selected, Target};
use noot_doc::{Id, SampleRef};
use std::path::PathBuf;

/// Writes the SoundFont file of the tests into the folder of a session.
fn tiny_file(studio: &Studio, name: &str) -> PathBuf {
    let path = studio.folder.join(name);
    std::fs::write(&path, sound_font::tiny().bytes()).unwrap();
    path
}

/// A session with an SF2 player that is wired to the output and selected. It has been
/// given the file `Tiny.sf2`.
fn playing_tiny() -> (Studio, Id, PathBuf) {
    let mut studio = Studio::new();
    let player = studio.add_wired(SF2_PLAYER);
    let file = tiny_file(&studio, "Tiny.sf2");
    studio.run(Action::LoadSample { module: player, slot: 0, path: file.clone() });
    studio.app.wait();
    studio.settle();
    (studio, player, file)
}

/// The instrument of an SF2 player.
fn instrument(studio: &Studio, player: Id) -> Option<SampleRef> {
    studio.app.doc().module(player).unwrap().samples[0].clone()
}

fn name_of_instrument(studio: &Studio, player: Id) -> String {
    instrument(studio, player).map_or("none".into(), |instrument| instrument.name)
}

fn choose(studio: &mut Studio, player: Id, instrument: usize) {
    studio.run(Action::ChooseInstrument { module: player, instrument });
    studio.app.wait();
}

/// How many cycles of a wave there are in a sound.
fn cycles(sound: &[f32]) -> usize {
    sound.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
}

/// Half a second of the A above middle C (note 69, 440 Hz) from the note keys, which play
/// the selected module. The note is left to die away after it.
fn an_a(studio: &mut Studio) -> Vec<f32> {
    studio.live.key(9, true);
    let heard = studio.sound(RATE / 2);
    studio.live.key(9, false);
    studio.sound(RATE);
    heard
}

// ---- An instrument out of a file

#[test]
fn a_soundfont_file_gives_an_sf2_player_its_first_instrument_which_plays_at_once() {
    let (mut studio, player, file) = playing_tiny();
    let tone = instrument(&studio, player).unwrap();
    assert_eq!((tone.name.as_str(), tone.file.as_str()), ("Tone", file.to_str().unwrap()));
    let zones = tone.zones.len() / noot_module_api::zone::FIELDS;
    assert_eq!(zones, 2, "one sound for the low keys and one for the high keys");
    assert_eq!(studio.app.undo_label(), Some("Choose Tone for SF2 player"));

    // The low sound of the file is the A at 220 Hz. This key is an octave above it.
    let heard = an_a(&mut studio);
    assert!(cycles(&heard).abs_diff(220) <= 1, "440 Hz for half a second: {}", cycles(&heard));
    assert!(peak(&heard[RATE / 4..]) > 0.05, "{}", peak(&heard[RATE / 4..]));
}

#[test]
fn the_instruments_of_the_file_are_listed_for_the_selected_player_by_bank_and_number() {
    let (mut studio, player, file) = playing_tiny();
    studio.app.wait();
    let listed = studio.app.instruments(file.to_str().unwrap()).unwrap().as_ref().unwrap();
    let listed: Vec<_> = listed.iter().map(|i| (i.bank, i.number, i.name.as_str())).collect();
    assert_eq!(listed, [(0, 0, "Tone"), (0, 1, "Quiet tone"), (0, 2, "Soft and loud"), (128, 0, "Kit")]);

    // A file is looked through only when its player is selected: the list is for its panel.
    let other = tiny_file(&studio, "Other.sf2");
    studio.run(Action::Select(Selected::Nothing));
    studio.run(Action::LoadSample { module: player, slot: 0, path: other.clone() });
    studio.app.wait();
    studio.settle();
    studio.app.wait();
    assert!(studio.app.instruments(other.to_str().unwrap()).is_none());
    studio.run(Action::Select(Selected::Module(player)));
    studio.settle();
    studio.app.wait();
    assert!(studio.app.instruments(other.to_str().unwrap()).is_some());
}

#[test]
fn another_instrument_of_the_file_is_chosen_as_one_step_to_undo() {
    let (mut studio, player, _) = playing_tiny();
    let loud = peak(&an_a(&mut studio)[RATE / 4..]);

    // The second in the list is the same sound, 10 dB down.
    choose(&mut studio, player, 1);
    assert_eq!(name_of_instrument(&studio, player), "Quiet tone");
    assert_eq!(studio.app.undo_label(), Some("Choose Quiet tone for SF2 player"));
    let quiet = peak(&an_a(&mut studio)[RATE / 4..]);
    assert!((quiet / loud - 0.316).abs() < 0.02, "{quiet} against {loud}");

    studio.keys(&["Ctrl+Z"]);
    assert_eq!(name_of_instrument(&studio, player), "Tone");
    let again = peak(&an_a(&mut studio)[RATE / 4..]);
    assert!((again / loud - 1.0).abs() < 0.02, "{again} against {loud}");
}

#[test]
fn an_instrument_chosen_while_a_note_sounds_takes_over_without_harm() {
    let (mut studio, player, _) = playing_tiny();
    studio.live.key(9, true);
    studio.sound(RATE / 10);
    // The kit has one sound, which is short and is played once.
    choose(&mut studio, player, 3);
    let heard = studio.sound(RATE / 2);
    assert!(heard.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
    studio.live.key(9, false);
    studio.sound(RATE);

    let click = an_a(&mut studio);
    assert!(peak(&click[..RATE / 50]) > 0.05, "the click at the start of the note");
    assert_eq!(peak(&click[RATE / 10..]), 0.0, "and nothing after it");
}

#[test]
fn a_file_that_is_not_a_soundfont_file_is_refused_with_the_reason() {
    let (mut studio, player, _) = playing_tiny();
    let bad = studio.folder.join("Bad.sf2");
    std::fs::write(&bad, b"RIFF and then nothing of use").unwrap();
    studio.run(Action::LoadSample { module: player, slot: 0, path: bad });
    studio.app.wait();
    assert_eq!(studio.app.status, "Bad.sf2 was not loaded: not a SoundFont file that can be read");
    assert_eq!(name_of_instrument(&studio, player), "Tone", "the player keeps what it had");
}

#[test]
fn a_soundfont_file_goes_into_an_sf2_player_and_a_sample_file_does_not() {
    let (mut studio, player, file) = playing_tiny();
    let wav = studio.wav("Kick.wav", 0.5, 100);
    studio.run(Action::LoadSample { module: player, slot: 0, path: wav });
    studio.app.wait();
    assert_eq!(studio.app.status, "SF2 player plays SoundFont files (.sf2)");
    assert_eq!(name_of_instrument(&studio, player), "Tone");

    let sampler = studio.add("noot.sampler");
    studio.run(Action::LoadSample { module: sampler, slot: 0, path: file });
    studio.app.wait();
    assert_eq!(studio.app.status, "Tiny.sf2 is a SoundFont file: an SF2 player plays those");
    assert!(studio.app.doc().module(sampler).unwrap().samples[0].is_none());
}

#[test]
fn the_sound_of_an_instrument_is_not_opened_in_the_sample_editor() {
    let (mut studio, player, _) = playing_tiny();
    studio.run(Action::EditSample { module: player, slot: 0 });
    assert!(studio.app.view.sample.is_none());
    assert_eq!(studio.app.status, "The sound of an instrument out of a SoundFont file is not edited here");
}

#[test]
fn the_file_list_shows_soundfont_files_for_an_sf2_player_and_sample_files_for_a_sample_player() {
    let (mut studio, player, _) = playing_tiny();
    studio.wav("Kick.wav", 0.5, 100);
    let sampler = studio.add("noot.sampler");
    let mut files_for = |module: Id| {
        studio.run(Action::Browse(Purpose::Sample { module, slot: 0 }));
        studio.run(Action::PickerGo(studio.folder.clone()));
        let entries = studio.app.picker.as_ref().unwrap().entries.clone();
        entries.into_iter().filter(|entry| !entry.folder).map(|entry| entry.name).collect::<Vec<_>>()
    };
    assert_eq!(files_for(player), ["Tiny.sf2"]);
    assert_eq!(files_for(sampler), ["Kick.wav"]);

    // A file chosen in the list goes into the player.
    choose(&mut studio, player, 3);
    studio.run(Action::Browse(Purpose::Sample { module: player, slot: 0 }));
    studio.run(Action::PickerChoose(studio.folder.join("Tiny.sf2")));
    studio.app.wait();
    assert_eq!(name_of_instrument(&studio, player), "Tone");
}

// ---- A project with an instrument in it

#[test]
fn a_saved_project_plays_its_instrument_when_the_soundfont_file_is_gone() {
    let (mut studio, player, file) = playing_tiny();
    let project = studio.folder.join("Song.noot");
    studio.run(Action::SaveAs(project.clone()));
    studio.app.wait();
    std::fs::remove_file(&file).unwrap();

    let mut studio = Studio::in_folder(studio.folder.clone());
    studio.run(Action::Open(project));
    studio.app.wait();
    studio.run(Action::Select(Selected::Module(player)));
    studio.settle();
    let heard = an_a(&mut studio);
    assert!(cycles(&heard).abs_diff(220) <= 1 && peak(&heard) > 0.05, "its sound is kept in the project");

    // The other instruments are in the file, and the file is not there.
    studio.app.wait();
    assert!(studio.app.instruments(file.to_str().unwrap()).unwrap().is_err());
    choose(&mut studio, player, 1);
    assert!(studio.app.status.starts_with("Tiny.sf2 was not loaded: "), "{}", studio.app.status);
    assert_eq!(name_of_instrument(&studio, player), "Tone");
}

// ---- SoundFont files in the browser

/// A session with the browser open. Its folder of samples holds `Kick.wav` and `Tiny.sf2`.
fn browsing() -> Studio {
    let studio = Studio::new();
    for folder in ["samples", "config"] {
        std::fs::create_dir_all(studio.folder.join(folder)).unwrap();
    }
    studio.wav("samples/Kick.wav", 0.5, 100);
    tiny_file(&studio, "samples/Tiny.sf2");
    let settings = serde_json::json!({ "samples": studio.folder.join("samples") });
    std::fs::write(studio.folder.join("config/settings.json"), settings.to_string()).unwrap();

    let mut studio = Studio::in_folder(studio.folder);
    studio.run(Action::ShowBrowser(true));
    studio.app.wait();
    studio
}

fn use_item(studio: &mut Studio, name: &str, on: Target) {
    let found = studio.app.browser.items.iter().find(|item| item.name == name);
    let item = found.unwrap_or_else(|| panic!("the browser has no {name}")).clone();
    studio.run(Action::UseItem { item: Box::new(item), on });
    studio.app.wait();
}

const SOMEWHERE: Target = Target::Selected { or_at: [300.0, 200.0] };

/// The module that is selected, and what kind it is.
fn selected(studio: &Studio) -> (Id, String) {
    let Selected::Module(id) = studio.app.view.selected else { panic!("a module is selected") };
    (id, studio.app.doc().module(id).unwrap().kind.clone())
}

#[test]
fn the_browser_lists_soundfont_files_as_a_kind_of_their_own() {
    let mut studio = browsing();
    let of_kind = |kind| {
        let items = studio.app.browser.items.iter().filter(|item| item.kind == kind);
        items.map(|item| (item.name.clone(), item.note.clone())).collect::<Vec<_>>()
    };
    assert_eq!(of_kind(ItemKind::SoundFont), [("Tiny.sf2".to_string(), "samples".to_string())]);
    assert_eq!(of_kind(ItemKind::Sample), [("Kick.wav".to_string(), "samples".to_string())]);

    let sound_fonts = CATEGORIES.iter().position(|(name, _)| *name == "SF2").unwrap();
    studio.run(Action::SetBrowserCategory(sound_fonts));
    let listed: Vec<&str> = studio.app.browser_items().iter().map(|item| item.name.as_str()).collect();
    assert_eq!(listed, ["Tiny.sf2"]);
}

#[test]
fn a_soundfont_file_used_with_no_sf2_player_selected_gets_an_sf2_player_of_its_own() {
    let mut studio = browsing();
    studio.add("noot.sampler");
    use_item(&mut studio, "Tiny.sf2", SOMEWHERE);
    let (player, kind) = selected(&studio);
    assert_eq!((kind.as_str(), studio.app.doc().module(player).unwrap().pos), (SF2_PLAYER, [300.0, 200.0]));
    assert_eq!(name_of_instrument(&studio, player), "Tone");

    // With that player selected, the file goes into it, and no module is added.
    choose(&mut studio, player, 3);
    let modules = studio.app.doc().modules.len();
    use_item(&mut studio, "Tiny.sf2", SOMEWHERE);
    assert_eq!((name_of_instrument(&studio, player).as_str(), studio.app.doc().modules.len()), ("Tone", modules));
}

#[test]
fn a_soundfont_file_dropped_on_the_floor_gets_a_player_there_and_one_dropped_on_a_player_goes_into_it() {
    let mut studio = browsing();
    let first = studio.add(SF2_PLAYER);
    use_item(&mut studio, "Tiny.sf2", Target::Floor([640.0, 80.0]));
    let (second, _) = selected(&studio);
    assert_eq!(studio.app.doc().module(second).unwrap().pos, [640.0, 80.0]);
    assert_eq!(
        (name_of_instrument(&studio, first).as_str(), name_of_instrument(&studio, second).as_str()),
        ("none", "Tone")
    );

    use_item(&mut studio, "Tiny.sf2", Target::Module(first));
    assert_eq!(name_of_instrument(&studio, first), "Tone");
    choose(&mut studio, first, 3);
    use_item(&mut studio, "Tiny.sf2", Target::Slot { module: first, slot: 0 });
    assert_eq!(name_of_instrument(&studio, first), "Tone");
}

#[test]
fn a_soundfont_file_dropped_on_another_kind_of_module_is_refused_and_so_is_a_sample_on_an_sf2_player() {
    let mut studio = browsing();
    let sampler = studio.add("noot.sampler");
    use_item(&mut studio, "Tiny.sf2", Target::Module(sampler));
    assert_eq!(studio.app.status, "Tiny.sf2 is a SoundFont file: an SF2 player plays those");
    assert!(studio.app.doc().module(sampler).unwrap().samples.iter().all(Option::is_none));

    let player = studio.add(SF2_PLAYER);
    use_item(&mut studio, "Kick.wav", Target::Module(player));
    assert_eq!(studio.app.status, "SF2 player plays SoundFont files (.sf2)");
    assert_eq!(name_of_instrument(&studio, player), "none");

    // Used with the SF2 player selected, a sample gets a sample player of its own.
    let modules = studio.app.doc().modules.len();
    use_item(&mut studio, "Kick.wav", SOMEWHERE);
    assert_eq!(selected(&studio).1, "noot.sampler");
    assert_eq!(studio.app.doc().modules.len(), modules + 1);
}
