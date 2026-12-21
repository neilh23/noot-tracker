//! UtaNoot in a project: the project names its voice bank and holds nothing of it, the bank
//! is read from the disk, and the words in its slots are read for the bank. The bank is
//! made here, of tones.

mod common;

use common::*;
use noot_app::{Action, Purpose, Selected, Tab};
use noot_doc::Id;
use noot_modules::uta;
use std::path::{Path, PathBuf};

/// Writes a small bank into a folder: "a", "i" and "ka", each 400 ms of a tone at the A
/// below middle C. Its file says that its singer is called Tone.
fn a_bank(folder: &Path) -> PathBuf {
    let bank = folder.join("Bank of tones");
    std::fs::create_dir_all(&bank).unwrap();
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut list = String::new();
    for name in ["a", "i", "ka"] {
        let mut wav = hound::WavWriter::create(bank.join(format!("{name}.wav")), spec).unwrap();
        let wave = |n: usize| (std::f64::consts::TAU * 220.0 * n as f64 / 44_100.0).sin();
        (0..17_640).for_each(|n| wav.write_sample((wave(n) * 16_000.0) as i16).unwrap());
        wav.finalize().unwrap();
        list += &format!("{name}.wav={name},20,80,-350,20,10\n");
    }
    std::fs::write(bank.join("oto.ini"), list).unwrap();
    std::fs::write(bank.join("character.txt"), "name=Tone\n").unwrap();
    bank
}

/// A UtaNoot wired to the output, with the bank of tones.
fn with_a_bank() -> (Studio, Id) {
    let mut studio = Studio::new();
    let singer = studio.add_wired("noot.uta");
    let path = a_bank(&studio.folder);
    studio.run(Action::LoadSample { module: singer, slot: 0, path });
    (studio, singer)
}

fn module(studio: &Studio, id: Id) -> noot_doc::Module {
    studio.app.doc().module(id).unwrap().as_ref().clone()
}

/// Holds the Z key for a tenth of a second, with the note keys playing a module, and gives
/// the loudest of what is heard.
fn a_key_sounds(studio: &mut Studio, module: Id) -> f32 {
    studio.run(Action::Select(Selected::Module(module)));
    assert_eq!(studio.app.keys_play(), Some(module));
    studio.settle();
    studio.live.key(0, true);
    let heard = peak(&studio.sound(4800));
    studio.live.key(0, false);
    heard
}

#[test]
fn a_new_utanoot_keeps_its_steps_in_time_with_the_song_and_is_listed_with_the_voices() {
    let mut studio = Studio::new();
    let singer = studio.add("noot.uta");
    let knobs = studio.app.descriptor("noot.uta").unwrap().params.as_slice();
    let new = module(&studio, singer);
    let on_the_box: Vec<&str> = new.small.iter().map(|p| knobs[*p].name.as_str()).collect();
    assert_eq!((new.name.as_str(), on_the_box), ("UtaNoot", vec!["size", "vibrato", "consonants", "volume"]));
    assert_eq!(new.beats.get(&uta::STEP), Some(&0.25), "a step is a quarter of a beat");
    assert_eq!(studio.app.text_slots(&new), 16);
    assert!(studio.app.sings_with_a_bank(singer) && studio.app.bank(&new).is_none(), "it has no bank yet");
}

#[test]
fn a_bank_goes_into_utanoot_by_its_path_and_the_project_holds_nothing_of_it() {
    let (mut studio, singer) = with_a_bank();
    let slot = module(&studio, singer).samples[0].clone().unwrap();
    let path = studio.folder.join("Bank of tones");
    assert_eq!((slot.name.as_str(), slot.file.as_str()), ("Tone", path.to_str().unwrap()));
    assert_eq!(studio.app.undo_label(), Some("Load the voice bank Tone into UtaNoot"));
    assert!(
        studio.app.ready().words().ends_with("and 1 voice bank read from the disk"),
        "{}",
        studio.app.ready().words()
    );
    assert!(a_key_sounds(&mut studio, singer) > 0.02, "the note keys sing with it");

    let project = studio.folder.join("song.noot");
    studio.run(Action::SaveAs(project.clone()));
    studio.app.wait();
    let (stored, gone) = noot_storage::samples(&project).unwrap();
    assert!(stored.is_empty() && gone.is_empty(), "no sound in the project file");

    // Opened again, it reads the bank from where it is.
    let mut studio = Studio::in_folder(studio.folder.clone());
    studio.run(Action::Open(project));
    studio.app.wait();
    assert!(studio.app.ready().missing.is_empty());
    assert!(a_key_sounds(&mut studio, singer) > 0.02);
}

#[test]
fn a_project_whose_bank_has_gone_opens_and_its_module_is_silent_and_says_why() {
    let (mut studio, singer) = with_a_bank();
    let project = studio.folder.join("song.noot");
    studio.run(Action::SaveAs(project.clone()));
    studio.app.wait();
    std::fs::remove_dir_all(studio.folder.join("Bank of tones")).unwrap();

    let mut studio = Studio::in_folder(studio.folder.clone());
    studio.run(Action::Open(project));
    studio.app.wait();
    assert_eq!(studio.app.dialog, None, "the project opens");
    assert_eq!(studio.app.ready().missing, ["Tone"]);
    assert_eq!(studio.app.bank(&module(&studio, singer)).unwrap().err().unwrap(), "is not there");
    assert_eq!(a_key_sounds(&mut studio, singer), 0.0, "the module is silent");

    // With the bank loaded again, from wherever it now is, it sings as before.
    let path = a_bank(&studio.folder.join("moved"));
    studio.run(Action::LoadSample { module: singer, slot: 0, path });
    assert!(studio.app.ready().missing.is_empty());
    assert!(a_key_sounds(&mut studio, singer) > 0.02);
}

#[test]
fn what_is_no_bank_is_not_loaded_and_the_slot_stays_as_it_was() {
    let mut studio = Studio::new();
    let singer = studio.add_wired("noot.uta");
    let path = studio.wav("drum.wav", 0.5, 4800);
    studio.run(Action::LoadSample { module: singer, slot: 0, path });
    assert_eq!(studio.app.status, "drum.wav was not loaded as a voice bank: it is not a zip file");
    assert_eq!(module(&studio, singer).samples, [None]);
}

#[test]
fn the_file_list_for_a_bank_shows_folders_and_zip_files_and_a_folder_can_be_chosen() {
    let mut studio = Studio::new();
    let singer = studio.add_wired("noot.uta");
    let bank = a_bank(&studio.folder);
    studio.wav("drum.wav", 0.5, 4800);
    std::fs::write(studio.folder.join("packed.zip"), b"").unwrap();
    studio.run(Action::Browse(Purpose::Sample { module: singer, slot: 0 }));
    studio.run(Action::PickerGo(studio.folder.clone()));
    let listed: Vec<String> =
        studio.app.picker.as_ref().unwrap().entries.iter().map(|entry| entry.name.clone()).collect();
    assert!(listed.contains(&"Bank of tones".to_string()) && listed.contains(&"packed.zip".to_string()));
    assert!(!listed.contains(&"drum.wav".to_string()), "{listed:?}");

    studio.run(Action::PickerChoose(bank));
    assert_eq!(module(&studio, singer).samples[0].as_ref().map(|slot| slot.name.as_str()), Some("Tone"));
}

#[test]
fn the_words_of_a_slot_are_read_for_the_bank() {
    let (mut studio, singer) = with_a_bank();
    studio.run(Action::SetWords { module: singer, slot: 0, text: "ka[C4:2]i[:2] /a/".into(), done: true });
    let line = studio.app.read_line(&module(&studio, singer), 0, "ka[C4:2]i[:2] /a/");
    let letters: Vec<&str> = line.reading.notes.iter().map(|note| note.letters.as_str()).collect();
    assert_eq!(letters, ["ka", "i", "a"]);
    assert_eq!(line.pieces, Some(vec!["ka".to_string(), "i".to_string(), "a".to_string()]));
    assert_eq!((line.under(0), line.put_right), ("ka".to_string(), false), "its words are syllables, not English");

    // The Sung column of the pattern editor shows the syllables where they fall, for a slot
    // that is sung as a line.
    studio.run(Action::SingAllByNote { module: singer, on: false });
    studio.run(Action::AddPattern(singer));
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.run(Action::EnterNote(0));
    let pattern = studio.app.pattern().unwrap();
    let sung: Vec<(u32, String)> = studio.app.sung_in(pattern, 0).into_iter().collect();
    assert_eq!(sung, [(0, "ka".to_string()), (2, "i".to_string()), (4, "a".to_string())]);
}

#[test]
fn the_language_of_the_words_is_that_of_the_bank_until_another_is_chosen() {
    let (mut studio, singer) = with_a_bank();
    let under = |studio: &Studio, text: &str| {
        let line = studio.app.read_line(&module(studio, singer), 0, text);
        ((0..line.reading.notes.len()).map(|note| line.under(note)).collect::<Vec<_>>(), line.put_right)
    };
    // The bank has Japanese syllables: "kai" is "ka" and "i".
    assert_eq!(
        studio.app.language_of_bank(&module(&studio, singer)),
        (noot_sung::Language::OfTheBank, Some(uta::LANGUAGE))
    );
    assert_eq!(under(&studio, "kai"), (vec!["ka".to_string(), "i".to_string()], false));

    // As English it is one word, said as "k" and "eye": the nearest syllables are "ka" and
    // "i" in one note. How an English word is said can be put right.
    studio.run(Action::SetParam { module: singer, param: uta::LANGUAGE, value: 1.0, done: true });
    assert_eq!(under(&studio, "kai"), (vec!["ka + i".to_string()], true));
    assert_eq!(under(&studio, "か"), (vec!["ka".to_string()], true), "kana is still Japanese");
    studio.run(Action::Undo);
    assert_eq!(under(&studio, "kai").0, ["ka", "i"]);
}

#[test]
fn a_bank_is_not_opened_in_the_sample_editor() {
    let (mut studio, singer) = with_a_bank();
    studio.run(Action::EditSample { module: singer, slot: 0 });
    assert!(studio.app.view.sample.is_none());
    assert_eq!(studio.app.status, "A voice bank is read from the disk, and is not edited here");
}
