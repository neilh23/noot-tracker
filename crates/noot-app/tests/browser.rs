//! The browser: what it lists, the search, favourites and tags, hearing a sample before it is
//! loaded, putting things into the project, and presets.

mod common;

use common::*;
use noot_app::{Action, Audition, GROUP_OUT, Item, ItemKind, Purpose, Selected, Target};
use noot_doc::{Id, Plays};
use std::path::PathBuf;

/// A session with the browser open. Its settings name a folder of samples (`Kick hard.wav`,
/// `drums/Snare tight.wav` and `pads/Warm pad.wav`, each a second at its own steady level)
/// and a folder of projects (`Low tide.noot`).
fn browsing() -> Studio {
    let studio = Studio::new();
    let (samples, projects) = (studio.folder.join("samples"), studio.folder.join("projects"));
    for folder in ["samples/drums", "samples/pads", "projects", "config"] {
        std::fs::create_dir_all(studio.folder.join(folder)).unwrap();
    }
    studio.wav("samples/Kick hard.wav", 0.5, RATE);
    studio.wav("samples/drums/Snare tight.wav", 0.25, RATE);
    studio.wav("samples/pads/Warm pad.wav", 0.125, RATE);
    let settings = serde_json::json!({ "samples": samples, "projects": projects });
    std::fs::write(studio.folder.join("config/settings.json"), settings.to_string()).unwrap();

    let mut studio = Studio::in_folder(studio.folder);
    studio.run(Action::SaveAs(projects.join("Low tide.noot")));
    studio.app.wait();
    studio.run(Action::ShowBrowser(true));
    studio.app.wait();
    studio
}

/// The names of what the browser lists, in order.
fn listed(studio: &Studio) -> Vec<String> {
    studio.app.browser_items().iter().map(|item| item.name.clone()).collect()
}

/// The item of this name.
fn item(studio: &Studio, name: &str) -> Item {
    let found = studio.app.browser.items.iter().find(|item| item.name == name);
    found.unwrap_or_else(|| panic!("the browser has no {name}")).clone()
}

fn use_item(studio: &mut Studio, name: &str, on: Target) {
    let item = item(studio, name);
    studio.run(Action::UseItem { item: Box::new(item), on });
    studio.app.wait();
}

const SOMEWHERE: Target = Target::Selected { or_at: [300.0, 200.0] };

fn params(studio: &Studio, module: Id) -> Vec<f32> {
    studio.app.doc().module(module).unwrap().params.clone()
}

/// The names of the samples in the slots of a module.
fn slots(studio: &Studio, module: Id) -> Vec<Option<String>> {
    let named = |slot: &Option<noot_doc::SampleRef>| slot.as_ref().map(|sample| sample.name.clone());
    studio.app.doc().module(module).unwrap().samples.iter().map(named).collect()
}

/// Saves the settings of a module as a preset of this name, through the file list.
fn save_preset(studio: &mut Studio, module: Id, name: &str) -> PathBuf {
    studio.run(Action::Browse(Purpose::Preset { module }));
    let folder = studio.app.picker.as_ref().unwrap().folder.clone();
    studio.run(Action::PickerChoose(folder.join(name)));
    studio.app.wait();
    folder.join(format!("{name}.nootpreset"))
}

// ---- What is listed

#[test]
fn the_browser_lists_modules_presets_samples_and_projects_in_one_list() {
    let studio = browsing();
    let of_kind = |kind| {
        let items = studio.app.browser.items.iter().filter(|item| item.kind == kind);
        items.map(|item| (item.name.as_str(), item.note.as_str())).collect::<Vec<_>>()
    };
    assert!(of_kind(ItemKind::Module).contains(&("Simple synth", "")));
    // Every kind but the output of a group, which is made with its group, and the first
    // version of the piano: only the newest version of a module is listed.
    assert_eq!(of_kind(ItemKind::Module).len(), noot_modules::MODULES.len() - 2);
    assert_eq!(of_kind(ItemKind::Module).iter().filter(|(name, _)| *name == "Piano").count(), 1);
    assert!(!of_kind(ItemKind::Module).contains(&("Group out", "")));
    // A file has the folder it is in beside its name. Folders are looked through all the way down.
    assert_eq!(
        of_kind(ItemKind::Sample),
        [("Kick hard.wav", "samples"), ("Snare tight.wav", "drums"), ("Warm pad.wav", "pads")]
    );
    assert_eq!(of_kind(ItemKind::Project), [("Low tide.noot", "projects")]);
    // No preset has been saved yet: these are the ones that come with the modules.
    let that_come_with = |module: &str| {
        let presets = of_kind(ItemKind::Preset).into_iter().filter(|(_, note)| *note == module);
        presets.map(|(name, _)| name).collect::<Vec<_>>()
    };
    assert_eq!(that_come_with("Simple synth"), ["Bass", "Lead", "Pad", "Pluck"]);
    let strings = ["Bass guitar", "Harp", "Harpsichord", "Koto", "Nylon guitar", "Steel guitar"];
    assert_eq!(that_come_with("Plucked string"), strings);
    let pianos = ["Bar room", "Bright", "Concert grand", "Soft felt", "With other instruments"];
    assert_eq!(that_come_with("Piano"), pianos);
    let bowed = ["At the bridge", "Cello", "Double bass", "Legato cello", "Over the fingerboard"];
    let bowed: Vec<_> = bowed.into_iter().chain(["Plucked double bass", "Plucked violin", "Viola", "Violin"]).collect();
    assert_eq!(that_come_with("Bowed strings"), bowed);
    let woodwind = ["Bass clarinet", "Bassoon", "Clarinet", "Cor anglais", "Flute", "Oboe", "Piccolo", "Slurred flute"];
    assert_eq!(that_come_with("Woodwind"), woodwind);
    let brass = ["French horn", "Soft horn", "Trombone", "Trombone slide", "Trumpet", "Tuba"];
    assert_eq!(that_come_with("Brass"), brass);
    let timpani =
        ["damped by hand", "felt mallets", "soft mallets", "wooden sticks"].map(|with| format!("Timpani, {with}"));
    assert_eq!(that_come_with("Tuned percussion"), timpani);
    assert_eq!(that_come_with("FM synth"), ["Bell", "Brass", "Electric piano", "FM bass", "Organ"]);
    let voices = ["Child", "Deep throat singing", "Low drone", "Man", "Robot", "Soft choir", "Whisper"];
    let sung: Vec<_> = voices.into_iter().chain(["Whistled throat singing", "Woman"]).collect();
    assert_eq!(that_come_with("VocalNoot"), sung);
    assert_eq!(that_come_with("Organ"), ["Full organ", "Jazz organ", "Soft flutes"]);
    let chips = ["Chip kick", "Chip snare", "Laser", "Square lead", "Thin lead", "Triangle bass"];
    assert_eq!(that_come_with("Chip synth"), chips);
    assert_eq!(that_come_with("Noise source"), ["Record crackle", "Wind"]);
    let tables = ["Glass overtones", "Metal bell", "Pulse bass", "Sweeping pad", "Wide saw"];
    assert_eq!(that_come_with("Wavetable synth"), tables);
    assert_eq!(that_come_with("Granular synth"), ["Dust", "Frozen moment", "Slow walk", "Swarm"]);
    let tuned = ["As it was sung", "Put right, hard steps", "Put right, natural"];
    let tuned: Vec<_> =
        tuned.into_iter().chain(["Tuned by a pattern, hard steps", "Tuned by a pattern, sung"]).collect();
    assert_eq!(that_come_with("AutoNoot"), tuned);
    assert_eq!(that_come_with("UtaNoot"), ["As recorded", "Larger", "Robot", "Smaller", "Soft choir"]);
    let moods = ["Black water", "Cathedral", "Endless fall", "Iron", "Swarm", "Torn", "Two rooms", "Wind"];
    assert_eq!(that_come_with("Drone"), moods);
    let amps = ["Chord glow", "Edge of feedback", "For ever", "Hollow body", "Octave bloom", "Scream"];
    let amps: Vec<_> = amps.into_iter().chain(["Singing", "Squeal", "Warm stack"]).collect();
    assert_eq!(that_come_with("Feedbacker"), amps);
    let rave = ["Dominator", "Fifths", "Hoover", "Lo-fi major", "Mentasm", "Minor stab", "Reese", "Sampled 7th"];
    assert_eq!(that_come_with("Rave synth"), rave);
    let basses = ["808", "Donk", "FM wobble", "Growl", "Hard kick", "Hardbass", "Organ bass", "Reverse bass"];
    let basses: Vec<_> = basses.into_iter().chain(["Sub drop", "Talking", "Warp", "Wobble"]).collect();
    assert_eq!(that_come_with("EDM Bass"), basses);
    let kits = ["Bells", "Scrapyard", "Shipyard", "Soft mallets", "Tin cans", "Workshop"];
    assert_eq!(that_come_with("Metal drums"), kits);
    assert_eq!(that_come_with("FM drum"), ["Cowbell", "Hat", "Kick", "Snare", "Tom", "Zap"]);
    assert_eq!(that_come_with("Electronic drum"), ["Kick", "Low tom", "Rim", "Snare", "Tom", "Zap"]);
    assert_eq!(that_come_with("Kick"), ["Gabber", "Hard", "Long", "Round", "Tight"]);
    assert_eq!(that_come_with("Drum synth"), ["Boom", "Deep", "Plain kit", "Punch", "Tight"]);
    assert_eq!(that_come_with("Acid synth"), ["Classic", "Deep", "Pluck", "Rubber", "Scream"]);
    assert_eq!(that_come_with("Vocoder"), ["Classic", "Pad", "Robot", "Smooth", "Whisper"]);
    let machines =
        ["Broken deck", "Cassette", "Old record", "Old sampler", "Radio", "Studio tape", "Telephone", "Worn cassette"];
    assert_eq!(that_come_with("Lo-fi"), machines);
    assert_eq!(of_kind(ItemKind::Preset).len(), 169);
}

#[test]
fn a_folder_that_holds_the_source_code_of_noot_is_not_looked_through() {
    let studio = Studio::new();
    let projects = studio.folder.join("projects");
    // A copy of the source code lies below the folder of projects, with a project of its tests.
    let copy = projects.join("copy of noot");
    for folder in ["crates/noot-app", "crates/noot-storage/tests/corpus"] {
        std::fs::create_dir_all(copy.join(folder)).unwrap();
    }
    std::fs::create_dir_all(studio.folder.join("config")).unwrap();
    std::fs::write(copy.join("crates/noot-app/Cargo.toml"), "").unwrap();
    std::fs::write(copy.join("crates/noot-storage/tests/corpus/format-1.noot"), "").unwrap();
    std::fs::write(projects.join("Mine.noot"), "").unwrap();
    // The folder of samples is the source code that this test was built from.
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(source.join("crates/noot-storage/tests/corpus/format-1.noot").exists());
    let settings = serde_json::json!({ "samples": source, "projects": projects });
    std::fs::write(studio.folder.join("config/settings.json"), settings.to_string()).unwrap();

    let mut studio = Studio::in_folder(studio.folder);
    studio.run(Action::ShowBrowser(true));
    studio.app.wait();
    let files = studio.app.browser.items.iter().filter(|item| !item.path.as_os_str().is_empty());
    assert_eq!(files.map(|item| item.name.as_str()).collect::<Vec<_>>(), ["Mine.noot"]);
}

#[test]
fn nothing_is_looked_for_until_the_browser_is_shown_and_ctrl_b_shows_and_hides_it() {
    let mut studio = Studio::new();
    assert!(!studio.app.browser.shown && studio.app.browser.items.is_empty());
    studio.keys(&["Ctrl+B"]);
    studio.app.wait();
    assert!(studio.app.browser.shown);
    assert!(listed(&studio).contains(&"Sample player".to_string()));
    studio.keys(&["Ctrl+B"]);
    assert!(!studio.app.browser.shown);
}

#[test]
fn a_search_keeps_what_has_every_word_in_its_name_or_in_what_is_said_beside_it() {
    let mut studio = browsing();
    studio.run(Action::SearchBrowser("KICK".into()));
    // The module "Kick", every preset with the word in its name, the presets of the module
    // "Kick", which have its name beside them, and a file.
    let presets = ["Chip kick", "Gabber", "Hard", "Hard kick", "Kick", "Kick", "Long", "Round", "Tight"];
    let found: Vec<_> = ["Kick"].into_iter().chain(presets).chain(["Kick hard.wav"]).collect();
    assert_eq!(listed(&studio), found, "capital letters make no difference");
    studio.run(Action::SearchBrowser("wav drums".into()));
    assert_eq!(listed(&studio), ["Snare tight.wav"], "the folder a file is in counts");
    studio.run(Action::SearchBrowser("wav hard pad".into()));
    assert_eq!(listed(&studio), [] as [&str; 0], "every word has to be found");
    studio.run(Action::SearchBrowser("  ".into()));
    assert_eq!(listed(&studio).len(), studio.app.browser.items.len());
}

#[test]
fn the_list_can_keep_to_one_kind_of_thing() {
    let mut studio = browsing();
    let samples = noot_app::CATEGORIES.iter().position(|(name, _)| *name == "Samples").unwrap();
    studio.run(Action::SetBrowserCategory(samples));
    assert_eq!(listed(&studio), ["Kick hard.wav", "Snare tight.wav", "Warm pad.wav"]);
    studio.run(Action::SearchBrowser("a".into()));
    assert_eq!(listed(&studio), ["Kick hard.wav", "Snare tight.wav", "Warm pad.wav"]);
    studio.run(Action::SearchBrowser("simple".into()));
    assert_eq!(listed(&studio), [] as [&str; 0], "the synth is a module");
    studio.run(Action::SetBrowserCategory(0));
    assert_eq!(listed(&studio), ["Simple synth", "Bass", "Lead", "Pad", "Pluck"], "and the presets that come with it");
}

#[test]
fn modules_are_listed_in_groups_by_what_they_do_and_are_found_by_the_name_of_their_group() {
    let mut studio = browsing();
    let modules = noot_app::CATEGORIES.iter().position(|(name, _)| *name == "Modules").unwrap();
    studio.run(Action::SetBrowserCategory(modules));
    let groups: Vec<&str> =
        studio.app.browser_items().iter().map(|item| noot_app::MODULE_GROUPS[item.group].1).collect();
    let mut in_order = groups.clone();
    in_order.dedup();
    assert_eq!(
        in_order,
        [
            "Synths",
            "Drums",
            "Sample-Based",
            "Other Input",
            "Voice Manipulation",
            "Dynamics",
            "EQ and filter",
            "Delay and reverb",
            "Drive",
            "Modulation effects",
            "Live effects",
            "Note effects",
            "Utility",
            "Modulators",
            "Outputs",
            "Visualizers"
        ],
        "each group once, in this order"
    );
    // Inside a group, by name.
    assert_eq!(listed(&studio)[..4], ["Acid synth", "Bowed strings", "Brass", "Chip synth"]);

    // The inputs are in four groups: what works its sound out, the drums, what plays
    // samples that it loads, and the rest.
    studio.run(Action::SearchBrowser("synths".into()));
    assert_eq!(
        listed(&studio),
        [
            "Acid synth",
            "Bowed strings",
            "Brass",
            "Chip synth",
            "Drone",
            "EDM Bass",
            "FM synth",
            "Noise source",
            "Organ",
            "Piano",
            "Plucked string",
            "Rave synth",
            "Simple synth",
            "Sine",
            "Tuned percussion",
            "Wavetable synth",
            "Woodwind"
        ]
    );
    // The drums are together, whether they work their sound out or play recordings.
    studio.run(Action::SearchBrowser("drums".into()));
    assert_eq!(listed(&studio), ["Drum machine", "Drum synth", "Electronic drum", "FM drum", "Kick", "Metal drums"]);
    studio.run(Action::SearchBrowser("sample-based".into()));
    assert_eq!(
        listed(&studio),
        ["Beat slicer", "Clip player", "Granular synth", "Long file player", "Sample player", "SF2 player"]
    );
    studio.run(Action::SearchBrowser("other input".into()));
    assert_eq!(listed(&studio), ["Looper", "MIDI out", "Sound card in"]);

    studio.run(Action::SearchBrowser("note effects".into()));
    assert_eq!(listed(&studio), ["Arpeggiator", "Bouncing ball", "Chord generator"]);

    studio.run(Action::SearchBrowser("voice manipulation".into()));
    assert_eq!(listed(&studio), ["AutoNoot", "UtaNoot", "VocalNoot"]);

    studio.run(Action::SearchBrowser("dynamics".into()));
    assert_eq!(listed(&studio), ["Compressor", "Gate", "Limiter", "Multi-band compressor"]);
    studio.run(Action::SearchBrowser("modulation".into()));
    assert_eq!(
        listed(&studio),
        ["Chorus", "Flanger", "Phaser", "Pitch shifter", "Ring modulator", "Stereo spread", "Vocoder"]
    );
    studio.run(Action::SearchBrowser("live effects".into()));
    assert_eq!(listed(&studio), ["Beat repeat", "Effects loop", "Glitch", "Tape stop"]);
    studio.run(Action::SearchBrowser("drive".into()));
    assert_eq!(
        listed(&studio),
        ["Bit crusher", "Distortion", "Feedbacker", "Fuzz", "Lo-fi", "Overdrive", "Waveshaper"]
    );
}

#[test]
fn a_module_that_does_not_say_where_it_belongs_is_placed_by_its_ports() {
    use noot_module_api::*;
    // A module with these ports that says nothing more of itself.
    macro_rules! unsaid {
        ($name:ident, $inputs:expr, $outputs:expr) => {
            struct $name;
            impl Module for $name {
                const DESCRIPTOR: Descriptor =
                    Descriptor::new("test.unsaid", "Unsaid").inputs($inputs).outputs($outputs);

                fn new() -> Self {
                    $name
                }

                fn activate(&mut self, _: f64, _: usize) {}

                fn process(&mut self, _: &mut Process) {}
            }
        };
    }
    unsaid!(Maker, &[], &[Port::stereo("out")]);
    unsaid!(Changer, &[Port::stereo("in")], &[Port::stereo("out")]);
    unsaid!(Taker, &[Port::stereo("in")], &[]);
    unsaid!(Mover, &[], &[Port { name: Str::new("out"), channels: 1 }]);
    unsaid!(Listener, &[Port::stereo("in")], &[Port { name: Str::new("out"), channels: 1 }]);

    let group = |table: &ModuleTable| noot_app::MODULE_GROUPS[noot_app::group_of(table)].1;
    assert_eq!(group(table::<Maker>()), "Other Input", "sound out and none in");
    assert_eq!(group(table::<Changer>()), "Utility", "sound in and out: an effect of some kind");
    assert_eq!(group(table::<Taker>()), "Outputs", "sound in and none out");
    assert_eq!(group(table::<Mover>()), "Modulators", "one channel out is a value, not sound");
    assert_eq!(group(table::<Listener>()), "Modulators");
}

// ---- Favourites and tags

#[test]
fn favourites_can_be_listed_alone_and_are_remembered_by_the_next_session() {
    let mut studio = browsing();
    let (pad, synth) = (item(&studio, "Warm pad.wav"), item(&studio, "Simple synth"));
    studio.run(Action::SetFavourite { key: pad.key(), on: true });
    studio.run(Action::SetFavourite { key: synth.key(), on: true });
    assert!(studio.app.is_favourite(&pad) && !studio.app.is_favourite(&item(&studio, "Kick hard.wav")));
    studio.run(Action::SetBrowserFavourites(true));
    assert_eq!(listed(&studio), ["Simple synth", "Warm pad.wav"]);

    let mut later = Studio::in_folder(studio.folder.clone());
    later.run(Action::ShowBrowser(true));
    later.app.wait();
    later.run(Action::SetFavourite { key: synth.key(), on: false });
    later.run(Action::SetBrowserFavourites(true));
    assert_eq!(listed(&later), ["Warm pad.wav"]);
}

#[test]
fn an_item_is_given_tags_that_a_search_finds_and_that_the_list_can_keep_to() {
    let mut studio = browsing();
    let (kick, pad) = (item(&studio, "Kick hard.wav"), item(&studio, "Warm pad.wav"));
    studio.run(Action::SetTags { key: kick.key(), tags: "Punchy, lo-fi,, punchy ".into() });
    studio.run(Action::SetTags { key: pad.key(), tags: "lo-fi".into() });
    assert_eq!(studio.app.tags_of(&kick), ["lo-fi", "punchy"], "in small letters, in order, each once");
    assert_eq!(studio.app.tags_in_use(), ["lo-fi", "punchy"]);

    studio.run(Action::SearchBrowser("punchy".into()));
    assert_eq!(listed(&studio), ["Kick hard.wav"]);
    studio.run(Action::SearchBrowser(String::new()));
    studio.run(Action::SetBrowserTag(Some("lo-fi".into())));
    assert_eq!(listed(&studio), ["Kick hard.wav", "Warm pad.wav"]);

    // Once nothing has the tag, the list is no longer kept to it.
    studio.run(Action::SetTags { key: kick.key(), tags: String::new() });
    assert_eq!(listed(&studio), ["Warm pad.wav"]);
    studio.run(Action::SetTags { key: pad.key(), tags: " ".into() });
    assert_eq!(studio.app.browser.tag, None);
    assert_eq!(studio.app.tags_in_use(), [] as [&str; 0]);
}

// ---- Hearing a sample

#[test]
fn a_sample_is_heard_when_it_is_chosen_and_stops_when_it_is_chosen_again() {
    let mut studio = browsing();
    let kick = item(&studio, "Kick hard.wav");
    studio.run(Action::ChooseItem(Box::new(kick.clone())));
    studio.app.wait();
    assert_eq!(studio.app.browser.chosen, Some(kick.clone()));
    assert_eq!(studio.sound(256)[100], 0.5, "the level of that file, with nothing loaded into the project");
    assert_eq!(studio.app.auditioning(), Some((&Audition::File(kick.path.clone()), 256)));
    assert_eq!(slots(&studio, studio.main_out()), [] as [Option<String>; 0]);

    studio.run(Action::ChooseItem(Box::new(kick.clone())));
    assert_eq!(studio.app.auditioning(), None);
    let sound = studio.sound(512);
    assert!(sound[0] > 0.4 && sound[300] == 0.0 && biggest_step(&sound) < 0.01, "it fades away");
}

#[test]
fn choosing_another_sample_plays_that_one_in_place_of_the_first() {
    let mut studio = browsing();
    studio.run(Action::ChooseItem(Box::new(item(&studio, "Kick hard.wav"))));
    studio.app.wait();
    studio.sound(256);
    let snare = item(&studio, "Snare tight.wav");
    studio.run(Action::ChooseItem(Box::new(snare.clone())));
    studio.app.wait();
    assert_eq!(studio.sound(256)[100], 0.25);
    assert_eq!(studio.app.browser.heard.as_ref().map(|heard| heard.sound.frames()), Some(RATE));
    assert_eq!(studio.app.auditioning().map(|(of, _)| of.clone()), Some(Audition::File(snare.path)));
}

#[test]
fn a_sample_that_has_played_to_its_end_is_no_longer_being_heard() {
    let mut studio = browsing();
    studio.run(Action::ChooseItem(Box::new(item(&studio, "Kick hard.wav"))));
    studio.app.wait();
    studio.sound(RATE + 256);
    studio.app.tick();
    assert_eq!(studio.app.auditioning(), None);
}

#[test]
fn a_sample_heard_in_time_with_the_song_waits_for_the_next_beat() {
    let mut studio = browsing();
    studio.run(Action::SetPreviewInTime(true));
    studio.run(Action::Play);
    studio.sound(1000);
    studio.run(Action::ChooseItem(Box::new(item(&studio, "Kick hard.wav"))));
    studio.app.wait();
    let sound = studio.sound(RATE / 2);
    // A beat is half a second at 120 beats a minute.
    assert_eq!(sound.iter().position(|s| *s != 0.0), Some(RATE / 2 - 1000));

    let later = Studio::in_folder(studio.folder.clone());
    assert!(later.app.settings().preview_in_time, "the switch is remembered");
}

#[test]
fn hiding_the_browser_stops_what_it_was_playing() {
    let mut studio = browsing();
    studio.run(Action::ChooseItem(Box::new(item(&studio, "Kick hard.wav"))));
    studio.app.wait();
    studio.sound(256);
    studio.run(Action::ShowBrowser(false));
    assert_eq!(peak(&studio.sound(1024)[300..]), 0.0);
}

#[test]
fn a_file_that_is_not_sound_says_why_it_cannot_be_played() {
    let mut studio = browsing();
    std::fs::write(studio.folder.join("samples/Broken.wav"), "not a wav file").unwrap();
    studio.run(Action::ShowBrowser(true));
    studio.app.wait();
    studio.run(Action::ChooseItem(Box::new(item(&studio, "Broken.wav"))));
    studio.app.wait();
    assert!(studio.app.status.starts_with("Broken.wav cannot be played: "), "{}", studio.app.status);
    assert_eq!(studio.app.auditioning(), None);
}

// ---- Putting things into the project

#[test]
fn a_sample_goes_into_the_first_empty_slot_of_the_selected_sample_player() {
    let mut studio = browsing();
    let player = studio.add("noot.sampler");
    use_item(&mut studio, "Kick hard.wav", SOMEWHERE);
    use_item(&mut studio, "Warm pad.wav", SOMEWHERE);
    assert_eq!(slots(&studio, player)[..3], [Some("Kick hard.wav".into()), Some("Warm pad.wav".into()), None]);
    assert_eq!(studio.app.undo_label(), Some("Load Warm pad.wav into Sample player"));
    assert_eq!(studio.app.doc().modules.len(), 2, "no module was added");
}

#[test]
fn a_sample_used_with_no_sample_player_selected_gets_a_sample_player_of_its_own() {
    let mut studio = browsing();
    let synth = studio.add("noot.synth");
    use_item(&mut studio, "Kick hard.wav", SOMEWHERE);
    let Selected::Module(player) = studio.app.view.selected else { panic!("the new module is selected") };
    assert_ne!(player, synth);
    let module = studio.app.doc().module(player).unwrap().clone();
    assert_eq!((module.kind.as_str(), module.pos), ("noot.sampler", [300.0, 200.0]));
    assert_eq!(slots(&studio, player)[0], Some("Kick hard.wav".into()));
}

#[test]
fn a_sample_dropped_on_the_floor_gets_a_sample_player_there_whatever_is_selected() {
    let mut studio = browsing();
    let first = studio.add("noot.sampler");
    use_item(&mut studio, "Kick hard.wav", Target::Floor([640.0, 80.0]));
    let Selected::Module(second) = studio.app.view.selected else { panic!("the new module is selected") };
    assert_eq!(studio.app.doc().module(second).unwrap().pos, [640.0, 80.0]);
    assert_eq!(slots(&studio, second)[0], Some("Kick hard.wav".into()));
    assert_eq!(slots(&studio, first)[0], None);
}

#[test]
fn a_sample_dropped_on_a_slot_goes_into_that_slot_and_on_a_module_into_its_first_empty_one() {
    let mut studio = browsing();
    let player = studio.add("noot.sampler");
    use_item(&mut studio, "Kick hard.wav", Target::Slot { module: player, slot: 2 });
    use_item(&mut studio, "Warm pad.wav", Target::Module(player));
    use_item(&mut studio, "Snare tight.wav", Target::Slot { module: player, slot: 2 });
    let (pad, snare) = (Some("Warm pad.wav".to_string()), Some("Snare tight.wav".to_string()));
    assert_eq!(slots(&studio, player)[..4], [pad, None, snare, None]);
}

#[test]
fn a_sample_dropped_on_a_module_that_cannot_take_it_is_refused_with_the_reason() {
    let mut studio = browsing();
    let synth = studio.add("noot.synth");
    use_item(&mut studio, "Kick hard.wav", Target::Module(synth));
    assert_eq!(studio.app.status, "Simple synth does not play samples");

    let player = studio.add("noot.sampler");
    for slot in 0..slots(&studio, player).len() {
        use_item(&mut studio, "Kick hard.wav", Target::Slot { module: player, slot });
    }
    use_item(&mut studio, "Warm pad.wav", Target::Module(player));
    assert_eq!(studio.app.status, "Every slot of Sample player is full: drop Warm pad.wav on the slot to replace");
    assert!(slots(&studio, player).iter().all(|slot| slot.as_deref() == Some("Kick hard.wav")));
}

#[test]
fn a_module_from_the_browser_is_added_at_the_place_given() {
    let mut studio = browsing();
    use_item(&mut studio, "Delay", Target::Floor([120.0, 340.0]));
    let delay = studio.app.doc().modules.last().unwrap().clone();
    assert_eq!((delay.kind.as_str(), delay.pos), ("noot.delay", [120.0, 340.0]));
    assert_eq!(studio.app.undo_label(), Some("Add Delay"));

    use_item(&mut studio, "Delay", Target::Module(delay.id));
    assert_eq!(studio.app.status, "Drop Delay on the floor to add it");
}

#[test]
fn a_project_from_the_browser_is_opened_and_changes_that_are_not_saved_are_asked_about_first() {
    let mut studio = browsing();
    studio.add("noot.synth");
    use_item(&mut studio, "Low tide.noot", SOMEWHERE);
    let asked = studio.app.dialog.clone().expect("a question");
    assert_eq!(asked.title, "Low tide has changes that are not saved");

    studio.run(asked.choices[0].1.clone());
    studio.app.wait();
    assert_eq!(studio.app.doc().modules.len(), 1, "the project as it was saved, without the synth");
}

// ---- Presets

#[test]
fn the_settings_of_a_module_are_saved_as_a_preset_which_the_browser_then_lists() {
    let mut studio = browsing();
    let synth = studio.add("noot.synth");
    let file = save_preset(&mut studio, synth, "Bright lead");
    assert!(file.ends_with("config/presets/noot.synth/Bright lead.nootpreset") && file.exists(), "{file:?}");
    assert_eq!(studio.app.status, "Saved the settings of Simple synth as the preset Bright lead");
    assert_eq!(studio.app.picker, None);

    let preset = item(&studio, "Bright lead");
    assert_eq!(
        (preset.kind, preset.module.as_str(), preset.note.as_str()),
        (ItemKind::Preset, "noot.synth", "Simple synth")
    );
    studio.run(Action::SearchBrowser("simple".into()));
    let presets = ["Simple synth", "Bass", "Bright lead", "Lead", "Pad", "Pluck"];
    assert_eq!(listed(&studio), presets, "the module a preset is for counts in a search");
}

/// The settings of a module, by name.
fn setting(studio: &Studio, module: Id, name: &str) -> f32 {
    let m = studio.app.doc().module(module).unwrap();
    let settings = studio.app.descriptor(&m.kind).unwrap().params.as_slice();
    m.params[settings.iter().position(|setting| setting.name.as_str() == name).unwrap()]
}

#[test]
fn a_preset_that_comes_with_a_module_is_listed_with_no_file_behind_it() {
    let studio = browsing();
    let bass = item(&studio, "Bass");
    assert_eq!((bass.kind, bass.module.as_str(), bass.note.as_str()), (ItemKind::Preset, "noot.synth", "Simple synth"));
    assert_eq!(bass.path, PathBuf::new());
    assert_eq!(bass.key(), "preset:noot.synth:Bass", "what it is told apart by, as a favourite or with a tag");
}

#[test]
fn a_preset_that_comes_with_a_module_sets_every_setting_as_one_step_to_undo() {
    use noot_modules::synth::{CUTOFF, NO_OCTAVE, OCTAVE};
    let mut studio = browsing();
    let synth = studio.add("noot.synth");
    let new = params(&studio, synth);

    use_item(&mut studio, "Bass", SOMEWHERE);
    assert_eq!(studio.app.undo_label(), Some("Load preset Bass into Simple synth"));
    assert_eq!(params(&studio, synth)[OCTAVE], NO_OCTAVE as f32 - 1.0, "a bass is played an octave down");
    assert!(params(&studio, synth)[CUTOFF] < new[CUTOFF], "and is darker");

    // The lead says nothing of the octave: it is where it is in a new synth.
    use_item(&mut studio, "Lead", SOMEWHERE);
    assert_eq!(params(&studio, synth)[OCTAVE], NO_OCTAVE as f32);
    studio.keys(&["Ctrl+Z", "Ctrl+Z"]);
    assert_eq!(params(&studio, synth), new);
}

#[test]
fn a_preset_that_comes_with_a_module_is_refused_by_a_module_of_another_kind_and_makes_its_own_on_the_floor() {
    let mut studio = browsing();
    let delay = studio.add("noot.delay");
    use_item(&mut studio, "Pad", Target::Module(delay));
    assert_eq!(studio.app.status, "Pad is a preset for Simple synth, and Delay is Delay");

    use_item(&mut studio, "Pad", Target::Floor([300.0, 200.0]));
    let added = studio.app.doc().modules.last().unwrap().clone();
    assert_eq!(added.kind, "noot.synth");
    assert!(setting(&studio, added.id, "attack") > 100.0, "a pad comes in slowly");
}

#[test]
fn a_preset_saved_for_the_random_modulator_loads_into_an_lfo_as_its_random_shape() {
    // There was a Random modulator once, with the settings "every", "smooth" and "depth".
    use noot_modules::lfo::{CYCLE, RANDOM, SQUARE};
    let mut studio = browsing();
    let folder = studio.app.presets().join("noot.random");
    std::fs::create_dir_all(&folder).unwrap();
    let preset = serde_json::json!({
        "format": 1,
        "module": "noot.random",
        "params": { "every": 250.0, "smooth": 0.75, "depth": 0.5 },
        "beats": { "every": 0.5 },
    });
    std::fs::write(folder.join("Jitter.nootpreset"), preset.to_string()).unwrap();
    studio.run(Action::ShowBrowser(false));
    studio.run(Action::ShowBrowser(true));
    studio.app.wait();
    let jitter = item(&studio, "Jitter");
    assert_eq!((jitter.module.as_str(), jitter.note.as_str()), ("noot.lfo", "LFO"));

    let lfo = studio.add("noot.lfo");
    studio.run(Action::SetParam { module: lfo, param: noot_modules::lfo::SHAPE, value: SQUARE as f32, done: true });
    use_item(&mut studio, "Jitter", SOMEWHERE);
    let loaded = ["cycle", "shape", "smooth", "depth"].map(|name| setting(&studio, lfo, name));
    assert_eq!(loaded, [250.0, RANDOM as f32, 0.75, 0.5]);
    assert_eq!(studio.app.doc().module(lfo).unwrap().beats.get(&CYCLE), Some(&0.5), "its time is still in beats");
}

#[test]
fn a_preset_saved_when_a_setting_had_another_name_still_sets_it() {
    // The threshold of a gate was its "level" once. Its hold is held in beats here.
    let mut studio = browsing();
    let folder = studio.app.presets().join("noot.gate");
    std::fs::create_dir_all(&folder).unwrap();
    let preset = serde_json::json!({
        "format": 1,
        "module": "noot.gate",
        "params": { "level": -20.0, "hold": 80.0 },
    });
    std::fs::write(folder.join("Chopped.nootpreset"), preset.to_string()).unwrap();
    // The pitch of a pitch shifter was its "semitones", and held nowhere but in the preset.
    let folder = studio.app.presets().join("noot.pitch");
    std::fs::create_dir_all(&folder).unwrap();
    let preset =
        serde_json::json!({ "format": 1, "module": "noot.pitch", "params": { "semitones": 7.0, "cents": -5.0 } });
    std::fs::write(folder.join("Fifth up.nootpreset"), preset.to_string()).unwrap();
    studio.run(Action::ShowBrowser(false));
    studio.run(Action::ShowBrowser(true));
    studio.app.wait();

    let gate = studio.add("noot.gate");
    use_item(&mut studio, "Chopped", SOMEWHERE);
    assert_eq!(["threshold", "hold"].map(|name| setting(&studio, gate, name)), [-20.0, 80.0]);
    let shifter = studio.add("noot.pitch");
    use_item(&mut studio, "Fifth up", SOMEWHERE);
    assert_eq!(["pitch", "fine"].map(|name| setting(&studio, shifter, name)), [7.0, -5.0]);
}

#[test]
fn a_preset_saved_for_the_reverb_before_it_had_types_loads_as_the_sound_it_was() {
    use noot_modules::reverb;
    let mut studio = browsing();
    let folder = studio.app.presets().join("noot.reverb");
    std::fs::create_dir_all(&folder).unwrap();
    let preset = serde_json::json!({
        "format": 1,
        "module": "noot.reverb",
        "params": { "decay": 4000.0, "damp": 0.2, "pre-delay": 30.0, "width": 0.8, "mix": 0.5 },
    });
    std::fs::write(folder.join("Big room.nootpreset"), preset.to_string()).unwrap();
    studio.run(Action::ShowBrowser(false));
    studio.run(Action::ShowBrowser(true));
    studio.app.wait();

    let room = studio.add("noot.reverb");
    studio.run(Action::SetParam { module: room, param: reverb::TYPE, value: reverb::SPRING as f32, done: true });
    use_item(&mut studio, "Big room", SOMEWHERE);
    let loaded = params(&studio, room);
    assert_eq!(loaded[..5], [4000.0, 0.2, 30.0, 0.8, 0.5]);
    // A hall of the usual size, with no low cut, no movement and no first reflections.
    assert_eq!(loaded[5..], [reverb::HALL as f32, 0.5, 20.0, 0.0, 0.0]);
}

#[test]
fn a_preset_is_loaded_into_the_selected_module_of_its_kind_as_one_step_to_undo() {
    let mut studio = browsing();
    let synth = studio.add("noot.synth");
    studio.run(Action::SetParam { module: synth, param: noot_modules::synth::CUTOFF, value: 5000.0, done: true });
    studio.run(Action::SetParam { module: synth, param: noot_modules::synth::RESONANCE, value: 0.75, done: true });
    let bright = params(&studio, synth);
    save_preset(&mut studio, synth, "Bright lead");
    studio.run(Action::SetParam { module: synth, param: noot_modules::synth::CUTOFF, value: 300.0, done: true });
    studio.run(Action::SetParam { module: synth, param: noot_modules::synth::RESONANCE, value: 0.0, done: true });
    let dull = params(&studio, synth);

    use_item(&mut studio, "Bright lead", SOMEWHERE);
    assert_eq!(params(&studio, synth), bright);
    assert_eq!(studio.app.undo_label(), Some("Load preset Bright lead into Simple synth"));
    assert_eq!(studio.app.doc().modules.len(), 2, "no module was added");
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(params(&studio, synth), dull);
}

#[test]
fn a_preset_keeps_which_time_settings_are_held_in_beats() {
    let mut studio = browsing();
    let delay = studio.add("noot.delay");
    studio.run(Action::HoldInBeats { module: delay, param: noot_modules::delay::TIME, on: true });
    studio.run(Action::SetBeats { module: delay, param: noot_modules::delay::TIME, beats: 0.5, done: true });
    save_preset(&mut studio, delay, "Eighths");
    studio.run(Action::HoldInBeats { module: delay, param: noot_modules::delay::TIME, on: false });

    use_item(&mut studio, "Eighths", SOMEWHERE);
    assert_eq!(studio.app.doc().module(delay).unwrap().beats.get(&noot_modules::delay::TIME), Some(&0.5));
}

#[test]
fn a_preset_used_while_another_kind_of_module_is_selected_gets_a_module_of_its_own() {
    let mut studio = browsing();
    let synth = studio.add("noot.synth");
    studio.run(Action::SetParam { module: synth, param: noot_modules::synth::CUTOFF, value: 5000.0, done: true });
    save_preset(&mut studio, synth, "Bright lead");
    studio.add("noot.delay");

    use_item(&mut studio, "Bright lead", SOMEWHERE);
    let Selected::Module(new) = studio.app.view.selected else { panic!("the new module is selected") };
    let module = studio.app.doc().module(new).unwrap().clone();
    assert_eq!((module.kind.as_str(), module.pos), ("noot.synth", [300.0, 200.0]));
    assert_eq!(module.params[noot_modules::synth::CUTOFF], 5000.0);
    assert_ne!(new, synth);
}

#[test]
fn a_preset_dropped_on_a_module_of_another_kind_is_refused_with_the_reason() {
    let mut studio = browsing();
    let synth = studio.add("noot.synth");
    save_preset(&mut studio, synth, "Bright lead");
    let delay = studio.add("noot.delay");
    let before = params(&studio, delay);
    use_item(&mut studio, "Bright lead", Target::Module(delay));
    assert_eq!(studio.app.status, "Bright lead is a preset for Simple synth, and Delay is Delay");
    assert_eq!(params(&studio, delay), before);
}

#[test]
fn saving_a_preset_under_a_name_that_is_taken_asks_first() {
    let mut studio = browsing();
    let synth = studio.add("noot.synth");
    let file = save_preset(&mut studio, synth, "Bright lead");
    studio.run(Action::SetParam { module: synth, param: noot_modules::synth::CUTOFF, value: 300.0, done: true });
    let first = std::fs::read(&file).unwrap();

    save_preset(&mut studio, synth, "Bright lead.nootpreset");
    let asked = studio.app.dialog.clone().expect("a question");
    assert_eq!(asked.title, "The preset Bright lead is already there");
    assert_eq!(std::fs::read(&file).unwrap(), first, "not yet");
    studio.run(asked.choices[0].1.clone());
    assert_ne!(std::fs::read(&file).unwrap(), first);
    assert_eq!(studio.app.dialog, None);
}

#[test]
fn a_preset_is_read_by_the_names_of_the_settings_and_a_value_out_of_range_is_brought_into_it() {
    let mut studio = browsing();
    let synth = studio.add("noot.synth");
    let before = params(&studio, synth);
    let folder = studio.app.presets().join("noot.synth");
    std::fs::create_dir_all(&folder).unwrap();
    let preset = serde_json::json!({
        "format": 1,
        "module": "noot.synth",
        "params": { "resonance": 0.5, "cutoff": 99_000.0, "a setting this synth no longer has": 1.0 },
    });
    std::fs::write(folder.join("By hand.nootpreset"), preset.to_string()).unwrap();
    studio.run(Action::ShowBrowser(true));
    studio.app.wait();

    use_item(&mut studio, "By hand", SOMEWHERE);
    let after = params(&studio, synth);
    assert_eq!(after[noot_modules::synth::RESONANCE], 0.5);
    assert_eq!(after[noot_modules::synth::CUTOFF], 20_000.0, "as high as the cutoff goes");
    assert_eq!(after[noot_modules::synth::VOLUME], before[noot_modules::synth::VOLUME], "what it does not name stays");
}

#[test]
fn a_preset_made_by_a_later_version_or_for_a_module_that_is_not_there_is_not_listed() {
    let mut studio = browsing();
    let folder = studio.app.presets().join("elsewhere");
    std::fs::create_dir_all(&folder).unwrap();
    let later = serde_json::json!({ "format": 2, "module": "noot.synth", "params": {} });
    let unknown = serde_json::json!({ "format": 1, "module": "someone.elses", "params": {} });
    std::fs::write(folder.join("Later.nootpreset"), later.to_string()).unwrap();
    std::fs::write(folder.join("Unknown.nootpreset"), unknown.to_string()).unwrap();
    std::fs::write(folder.join("Scribble.nootpreset"), "not a preset").unwrap();
    studio.run(Action::ShowBrowser(true));
    studio.app.wait();
    let saved = |item: &&Item| item.kind == ItemKind::Preset && item.path != PathBuf::new();
    assert_eq!(studio.app.browser.items.iter().filter(saved).count(), 0);
}

// ---- Saved groups

/// The place of the mix knob among the settings of the synth.
const MIX: usize = 4;

/// A synth called Kick through a delay, the two in a group called Drums with the mix knob
/// of the synth on its box, and Drums with a sine called Bass in a group called Rhythm.
fn rhythm(studio: &mut Studio) -> Id {
    let (kick, delay, bass) = (studio.add("noot.synth"), studio.add("noot.delay"), studio.add("noot.sine"));
    studio.run(Action::RenameModule { id: kick, name: "Kick".into() });
    studio.run(Action::RenameModule { id: bass, name: "Bass".into() });
    studio.run(Action::AddLink { from: kick, to: delay });
    studio.run(Action::SetParam { module: kick, param: MIX, value: 0.25, done: true });
    studio.run(Action::Select(Selected::Module(kick)));
    studio.run(Action::SelectAlso(delay));
    studio.run(Action::GroupSelected);
    let Selected::Group(drums) = studio.app.view.selected else { panic!("no group is selected") };
    studio.run(Action::RenameGroup { id: drums, name: "Drums".into() });
    studio.run(Action::ShowOutside {
        group: drums,
        param: noot_doc::ParamRef { module: kick, param: MIX },
        show: true,
    });
    studio.run(Action::SelectAlso(bass));
    studio.run(Action::GroupSelected);
    let Selected::Group(rhythm) = studio.app.view.selected else { panic!("no group is selected") };
    studio.run(Action::RenameGroup { id: rhythm, name: "Rhythm".into() });
    rhythm
}

#[test]
fn a_group_is_saved_as_a_file_which_the_browser_then_lists() {
    let mut studio = browsing();
    let rhythm = rhythm(&mut studio);
    studio.run(Action::SaveGroup(rhythm));
    studio.app.wait();
    assert!(studio.folder.join("config/groups/Rhythm.nootgroup").exists());
    assert_eq!(studio.app.status, "Saved Rhythm for other projects: the browser lists it as the group Rhythm");
    let saved = item(&studio, "Rhythm");
    assert_eq!((saved.kind, saved.note.as_str()), (ItemKind::Group, "3 modules"));

    // A file is never written over: saved again, it has a number.
    studio.run(Action::SaveGroup(rhythm));
    studio.app.wait();
    assert!(studio.folder.join("config/groups/Rhythm 2.nootgroup").exists());

    // A name with what no file name can have is saved under one that a file can have.
    studio.run(Action::RenameGroup { id: rhythm, name: "Drums/Bass".into() });
    studio.run(Action::SaveGroup(rhythm));
    studio.app.wait();
    assert!(studio.folder.join("config/groups/Drums-Bass.nootgroup").exists());
    assert_eq!(studio.app.status, "Saved Drums/Bass for other projects: the browser lists it as the group Drums-Bass");
}

#[test]
fn a_saved_group_is_added_with_its_modules_links_knobs_and_the_groups_inside_it() {
    let mut studio = browsing();
    let rhythm = rhythm(&mut studio);
    studio.run(Action::SaveGroup(rhythm));
    studio.app.wait();
    let before = studio.app.doc().clone();

    use_item(&mut studio, "Rhythm", Target::Floor([600.0, 400.0]));
    assert_eq!(studio.app.undo_label(), Some("Add the group Rhythm"));
    assert_eq!(studio.app.status, "Added the group Rhythm with its 3 modules");
    let doc = studio.app.doc();
    let new = || doc.modules.iter().filter(|m| before.module(m.id).is_none());
    let added: Vec<_> = new().filter(|m| m.kind != GROUP_OUT).collect();
    let names: Vec<&str> = added.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["Kick 2", "Delay 2", "Bass 2"], "under names the project does not have yet");
    let outs: Vec<&str> = new().filter(|m| m.kind == GROUP_OUT).map(|m| m.name.as_str()).collect();
    assert_eq!(outs, ["Out", "Out"], "and the output of each of its two groups, under the name that every output has");
    assert_eq!(added[0].params[MIX], 0.25, "as the knobs were set");
    assert_eq!(added[0].pos, [600.0, 400.0], "the first module is where the group was dropped");

    // The link from the kick to its delay, and the two groups, one inside the other.
    let linked = |link: &&std::sync::Arc<noot_doc::Link>| link.from == added[0].id && link.to == added[1].id;
    assert_eq!(doc.links.iter().filter(linked).count(), 1);
    let Selected::Group(outer) = studio.app.view.selected else { panic!("the group that was added is not selected") };
    let inner = doc.groups.iter().find(|group| group.parent == Some(outer)).unwrap();
    assert_eq!((doc.group(outer).unwrap().name.as_str(), inner.name.as_str()), ("Rhythm", "Drums"));
    assert_eq!(doc.members(outer).count(), 3);
    assert_eq!(doc.members(inner.id).map(|m| m.id).collect::<Vec<_>>(), [added[0].id, added[1].id]);
    assert_eq!(inner.shown, [noot_doc::ParamRef { module: added[0].id, param: MIX }], "the knob on its box");

    studio.run(Action::Undo);
    assert_eq!((studio.app.doc().modules.len(), studio.app.doc().groups.len()), (before.modules.len(), 2));
}

#[test]
fn a_group_saved_before_groups_had_outputs_is_added_with_outputs_that_its_loose_ends_go_to() {
    let mut studio = browsing();
    let rhythm = rhythm(&mut studio);
    studio.run(Action::SaveGroup(rhythm));
    studio.app.wait();

    // The file as it was written before: no outputs, and so no links to them. The links that
    // left a group were never saved.
    let file = studio.folder.join("config/groups/Rhythm.nootgroup");
    let mut saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let is_out = |module: &serde_json::Value| module["kind"] == GROUP_OUT;
    let outs: Vec<serde_json::Value> =
        saved["modules"].as_array().unwrap().iter().filter(|m| is_out(m)).map(|m| m["id"].clone()).collect();
    assert_eq!(outs.len(), 2, "one for each of its two groups");
    saved["modules"].as_array_mut().unwrap().retain(|module| !is_out(module));
    saved["links"].as_array_mut().unwrap().retain(|link| !outs.contains(&link["from"]) && !outs.contains(&link["to"]));
    saved["format"] = 10.into();
    std::fs::write(&file, saved.to_string()).unwrap();
    let before = studio.app.doc().clone();

    use_item(&mut studio, "Rhythm", Target::Floor([600.0, 400.0]));
    assert_eq!(studio.app.status, "Added the group Rhythm with its 3 modules");
    let doc = studio.app.doc();
    let name = |id: Id| match doc.group_with_out(id) {
        Some(group) => format!("out of {}", doc.group(group).unwrap().name),
        None => doc.module(id).unwrap().name.clone(),
    };
    let new = doc.links.iter().filter(|link| before.link(link.id).is_none());
    let mut wires: Vec<String> = new.map(|link| format!("{} > {}", name(link.from), name(link.to))).collect();
    wires.sort();
    // The delay and the bass sent their sound nowhere inside their groups: they sent it outside.
    let wanted =
        ["Bass 2 > out of Rhythm", "Delay 2 > out of Drums", "Kick 2 > Delay 2", "out of Drums > out of Rhythm"];
    assert_eq!(wires, wanted);
}

/// The newest module of a project that is not the output of a group: a group that is added has
/// its output after the modules that were put into it.
fn last_put_in(doc: &noot_doc::Document) -> &std::sync::Arc<noot_doc::Module> {
    doc.modules.iter().rfind(|module| module.kind != GROUP_OUT).unwrap()
}

/// Saves the project, and starts another one.
fn new_project(studio: &mut Studio) {
    studio.run(Action::Save);
    studio.app.wait();
    studio.run(Action::CreateProject { template: noot_app::EMPTY, name: "Other".into(), beside: false });
    assert!(studio.app.doc().modules.iter().all(|module| module.kind != "noot.sampler"));
}

#[test]
fn a_saved_group_takes_its_samples_and_everything_that_was_set_to_another_project() {
    use noot_app::Flag;
    let mut studio = browsing();
    let (player, voice) = (studio.add("noot.sampler"), studio.add("noot.vocal"));
    let path = studio.folder.join("samples/Kick hard.wav");
    studio.run(Action::LoadSample { module: player, slot: 1, path });
    studio.app.wait();
    studio.run(Action::SetWords { module: voice, slot: 0, text: "hello".into(), done: true });
    studio.run(Action::Select(Selected::Module(player)));
    studio.run(Action::SelectAlso(voice));
    studio.run(Action::GroupSelected);
    let Selected::Group(group) = studio.app.view.selected else { panic!("no group is selected") };
    studio.run(Action::RenameGroup { id: group, name: "Rack".into() });
    studio.run(Action::SetModuleVolume { id: group, volume: -6.0, done: true });
    studio.run(Action::SetModulePan { id: group, pan: 0.5, done: true });
    studio.run(Action::Toggle(group, Flag::Mute));
    studio.run(Action::SaveGroup(group));
    studio.app.wait();
    let sound = studio.app.sample(player, 1).unwrap().clone();
    let kick = studio.app.doc().module(player).unwrap().samples[1].clone();
    assert!(!listed(&studio).contains(&kick.as_ref().unwrap().hash), "its samples are not listed by themselves");

    new_project(&mut studio);
    use_item(&mut studio, "Rack", Target::Floor([600.0, 400.0]));
    studio.app.wait();
    let project = studio.folder.join("projects/Other.noot");
    studio.run(Action::SaveAs(project.clone()));
    studio.app.wait();
    // The new project has all of it in its own file.
    std::fs::remove_dir_all(studio.folder.join("config/groups")).unwrap();
    new_project(&mut studio);
    studio.run(Action::Open(project));
    studio.app.wait();
    let of_kind = |kind: &str| studio.app.doc().modules.iter().find(|module| module.kind == kind).unwrap().clone();
    let (player, voice) = (of_kind("noot.sampler"), of_kind("noot.vocal"));
    assert_eq!(player.samples[1], kick);
    assert_eq!(studio.app.sample(player.id, 1).unwrap().data, sound.data);
    assert_eq!(voice.text[0], "hello");
    let rack = studio.app.doc().group(player.group.unwrap()).unwrap();
    assert_eq!((rack.name.as_str(), rack.volume, rack.pan, rack.mute), ("Rack", -6.0, 0.5, true));
}

#[test]
fn a_saved_group_that_names_another_file_as_its_sample_is_added_without_it() {
    let mut studio = browsing();
    let player = studio.add("noot.sampler");
    studio.run(Action::LoadSample { module: player, slot: 1, path: studio.folder.join("samples/Kick hard.wav") });
    studio.app.wait();
    studio.run(Action::Select(Selected::Module(player)));
    studio.run(Action::GroupSelected);
    let Selected::Group(group) = studio.app.view.selected else { panic!("no group is selected") };
    studio.run(Action::RenameGroup { id: group, name: "Rack".into() });
    studio.run(Action::SaveGroup(group));
    studio.app.wait();
    // The file of the group is changed by hand: its sample is now a file outside its folder.
    let hash = studio.app.doc().module(player).unwrap().samples[1].clone().unwrap().hash;
    let groups = studio.folder.join("config/groups");
    std::fs::rename(groups.join("Rack.samples").join(&hash), groups.join("elsewhere")).unwrap();
    let file = groups.join("Rack.nootgroup");
    let text = std::fs::read_to_string(&file).unwrap().replace(&hash, "../elsewhere");
    std::fs::write(&file, text).unwrap();

    new_project(&mut studio);
    use_item(&mut studio, "Rack", Target::Floor([600.0, 400.0]));
    studio.app.wait();
    assert!(studio.app.status.starts_with("Some samples were not loaded: "), "{}", studio.app.status);
    let player = studio.app.doc().modules.iter().find(|module| module.kind == "noot.sampler").unwrap().id;
    assert!(studio.app.sample(player, 1).is_none());
}

#[test]
fn a_saved_group_with_a_sample_recorder_is_added_with_the_slot_it_records_into() {
    // Of the sample recorder that was added last.
    let into = |studio: &Studio| {
        let doc = studio.app.doc();
        let recorder = doc.modules.iter().rfind(|module| module.kind == "noot.sample_recorder").unwrap();
        let player = doc.modules.iter().find(|module| module.kind == "noot.sampler").map(|module| module.id);
        (recorder.records_into, player)
    };
    let mut studio = browsing();
    let (player, recorder) = (studio.add("noot.sampler"), studio.add("noot.sample_recorder"));
    studio.run(Action::RecordInto { module: recorder, into: Some((player, 3)) });
    // The recorder alone, and then the two together.
    for (name, with_the_player) in [("Catcher", false), ("Catcher and player", true)] {
        studio.run(Action::Select(Selected::Module(recorder)));
        if with_the_player {
            studio.run(Action::SelectAlso(player));
        }
        studio.run(Action::GroupSelected);
        let Selected::Group(group) = studio.app.view.selected else { panic!("no group is selected") };
        studio.run(Action::RenameGroup { id: group, name: name.into() });
        studio.run(Action::SaveGroup(group));
        studio.app.wait();
        studio.run(Action::Undo);
        studio.run(Action::Undo);
    }

    // In a project in which the numbers of those modules are the numbers of others.
    new_project(&mut studio);
    for _ in 0..4 {
        studio.add("noot.synth");
    }
    use_item(&mut studio, "Catcher and player", Target::Floor([600.0, 400.0]));
    studio.app.wait();
    let (records_into, player) = into(&studio);
    assert_eq!(records_into, Some((player.unwrap(), 3)));

    use_item(&mut studio, "Catcher", Target::Floor([800.0, 400.0]));
    studio.app.wait();
    assert_eq!(into(&studio).0, None, "the player was not saved with it");
}

#[test]
fn a_saved_group_whose_samples_are_gone_is_added_and_says_so() {
    let mut studio = browsing();
    let player = studio.add("noot.sampler");
    let path = studio.folder.join("samples/Kick hard.wav");
    studio.run(Action::LoadSample { module: player, slot: 0, path });
    studio.app.wait();
    studio.run(Action::GroupSelected);
    let Selected::Group(group) = studio.app.view.selected else { panic!("no group is selected") };
    studio.run(Action::RenameGroup { id: group, name: "Rack".into() });
    studio.run(Action::SaveGroup(group));
    studio.app.wait();
    std::fs::remove_dir_all(studio.folder.join("config/groups/Rack.samples")).unwrap();
    new_project(&mut studio);
    use_item(&mut studio, "Rack", Target::Floor([600.0, 400.0]));
    studio.app.wait();
    assert!(studio.app.doc().modules.iter().any(|module| module.kind == "noot.sampler"));
    assert!(studio.app.status.starts_with("Some samples were not loaded: Kick hard.wav"), "{}", studio.app.status);
}

#[test]
fn a_group_saved_when_there_was_a_random_modulator_is_added_with_an_lfo_in_its_place() {
    use noot_modules::{lfo, synth};
    let mut studio = browsing();
    let (lead, wobble) = (studio.add("noot.synth"), studio.add("noot.lfo"));
    studio.run(Action::RenameModule { id: wobble, name: "Wobble".into() });
    studio.run(Action::AddControl { from: wobble, to: lead, param: synth::CUTOFF });
    studio.run(Action::Select(Selected::Module(lead)));
    studio.run(Action::SelectAlso(wobble));
    studio.run(Action::GroupSelected);
    let Selected::Group(group) = studio.app.view.selected else { panic!("no group is selected") };
    studio.run(Action::RenameGroup { id: group, name: "Wobbly".into() });
    let smooth = noot_doc::ParamRef { module: wobble, param: lfo::SMOOTH };
    studio.run(Action::ShowOutside { group, param: smooth, show: true });
    studio.run(Action::SaveGroup(group));
    studio.app.wait();

    // The file as it was written when Wobble was a Random modulator. Its settings were
    // "every", "smooth" and "depth": smooth was the second, and was the knob on the box.
    let file = studio.folder.join("config/groups/Wobbly.nootgroup");
    let mut saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(
        (&saved["format"], &saved["modules"][1]["kind"]),
        (&serde_json::json!(13), &serde_json::json!("noot.lfo"))
    );
    saved["format"] = 1.into();
    saved["modules"][1]["kind"] = "noot.random".into();
    saved["modules"][1]["params"] = serde_json::json!([200.0, 0.25, 0.8]);
    saved["groups"][0]["shown"][0]["param"] = 1.into();
    std::fs::write(&file, saved.to_string()).unwrap();

    use_item(&mut studio, "Wobbly", Target::Floor([600.0, 400.0]));
    assert_eq!(studio.app.status, "Added the group Wobbly with its 2 modules");
    let doc = studio.app.doc();
    let added = last_put_in(doc);
    assert_eq!((added.name.as_str(), added.kind.as_str()), ("Wobble 2", "noot.lfo"));
    let as_an_lfo = [200.0, lfo::RANDOM as f32, 0.8, 0.0, 0.5, 0.25];
    assert_eq!(added.params, as_an_lfo, "cycle, shape, depth, phase, width and smooth");
    let Selected::Group(new) = studio.app.view.selected else { panic!("the group that was added is not selected") };
    let on_its_box = noot_doc::ParamRef { module: added.id, param: lfo::SMOOTH };
    assert_eq!(doc.group(new).unwrap().shown, [on_its_box], "the knob on its box is still its smooth");
    assert_eq!(studio.app.moves(added.id).len(), 1, "and it moves the cutoff of the synth beside it");
}

#[test]
fn a_group_saved_with_a_timpani_module_is_added_with_tuned_percussion_of_the_timpani_type() {
    use noot_modules::bars;
    let mut studio = browsing();
    let (lead, kettle) = (studio.add("noot.synth"), studio.add("noot.bars"));
    studio.run(Action::Select(Selected::Module(lead)));
    studio.run(Action::SelectAlso(kettle));
    studio.run(Action::GroupSelected);
    let Selected::Group(group) = studio.app.view.selected else { panic!("no group is selected") };
    studio.run(Action::RenameGroup { id: group, name: "Drums".into() });
    let ring = noot_doc::ParamRef { module: kettle, param: bars::RING };
    studio.run(Action::ShowOutside { group, param: ring, show: true });
    studio.run(Action::SaveGroup(group));
    studio.app.wait();

    // The file as it was written when there was a Timpani module. Its settings were the
    // mallet, "strike at", the ring, "key up" and the volume: the ring was the third, and
    // was the knob on the box of the group. Its own box had the mallet and "key up".
    let file = studio.folder.join("config/groups/Drums.nootgroup");
    let mut saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(saved["modules"][1]["kind"], "noot.bars");
    saved["format"] = 11.into();
    saved["modules"][1]["kind"] = "noot.timpani".into();
    saved["modules"][1]["params"] = serde_json::json!([0.9, 0.6, 2.0, 1.0, -6.0]);
    saved["modules"][1]["small"] = serde_json::json!([0, 3]);
    saved["groups"][0]["shown"][0]["param"] = 2.into();
    std::fs::write(&file, saved.to_string()).unwrap();

    use_item(&mut studio, "Drums", Target::Floor([600.0, 400.0]));
    assert_eq!(studio.app.status, "Added the group Drums with its 2 modules");
    let doc = studio.app.doc();
    let added = last_put_in(doc);
    assert_eq!(added.kind, "noot.bars");
    // The type, the mallet, "strike at", the ring, the sub-bass and the motor of a new
    // module, "key up" and the volume. After them is the roll of a new module, which is off.
    assert_eq!(added.params[..9], [bars::TIMPANI, 0.9, 0.6, 2.0, 0.5, 5.0, 0.5, bars::DAMPS, -6.0]);
    assert_eq!(added.params[bars::ROLL], 0.0);
    assert_eq!(added.small, [bars::MALLET, bars::KEY_UP]);
    let Selected::Group(new) = studio.app.view.selected else { panic!("the group that was added is not selected") };
    let on_its_box = noot_doc::ParamRef { module: added.id, param: bars::RING };
    assert_eq!(doc.group(new).unwrap().shown, [on_its_box], "the knob on its box is still the ring");
}

#[test]
fn a_group_saved_before_the_reverb_had_types_is_added_with_a_reverb_that_sounds_as_it_did() {
    let mut studio = browsing();
    let (lead, room) = (studio.add("noot.synth"), studio.add("noot.reverb"));
    studio.run(Action::Select(Selected::Module(lead)));
    studio.run(Action::SelectAlso(room));
    studio.run(Action::GroupSelected);
    let Selected::Group(group) = studio.app.view.selected else { panic!("no group is selected") };
    studio.run(Action::RenameGroup { id: group, name: "Roomy".into() });
    studio.run(Action::SaveGroup(group));
    studio.app.wait();

    // The file as it was written when a reverb had five settings: decay, damp, pre-delay,
    // width and mix.
    let file = studio.folder.join("config/groups/Roomy.nootgroup");
    let mut saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(saved["modules"][1]["kind"], "noot.reverb");
    saved["format"] = 2.into();
    saved["modules"][1]["params"] = serde_json::json!([3000.0, 0.4, 10.0, 1.0, 0.25]);
    std::fs::write(&file, saved.to_string()).unwrap();

    use_item(&mut studio, "Roomy", Target::Floor([600.0, 400.0]));
    assert_eq!(studio.app.status, "Added the group Roomy with its 2 modules");
    let added = last_put_in(studio.app.doc()).clone();
    // A hall of the usual size, with no low cut, no movement and no first reflections.
    assert_eq!(added.params, [3000.0, 0.4, 10.0, 1.0, 0.25, noot_modules::reverb::HALL as f32, 0.5, 20.0, 0.0, 0.0]);
}

#[test]
fn a_group_saved_before_two_modules_had_other_names_is_added_with_the_names_they_have_now() {
    let mut studio = browsing();
    let (recording, words) = (studio.add("noot.vocalnoot"), studio.add("noot.vocal"));
    studio.run(Action::Select(Selected::Module(recording)));
    studio.run(Action::SelectAlso(words));
    studio.run(Action::GroupSelected);
    let Selected::Group(group) = studio.app.view.selected else { panic!("no group is selected") };
    studio.run(Action::RenameGroup { id: group, name: "Voices".into() });
    studio.run(Action::SaveGroup(group));
    studio.app.wait();

    let file = studio.folder.join("config/groups/Voices.nootgroup");
    let mut saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!([0, 1].map(|n| saved["modules"][n]["name"].clone()), ["AutoNoot", "VocalNoot"]);
    saved["format"] = 8.into();
    saved["modules"][0]["name"] = "VocalNoot".into();
    saved["modules"][1]["name"] = "Vocal synth".into();
    std::fs::write(&file, saved.to_string()).unwrap();

    use_item(&mut studio, "Voices", Target::Floor([600.0, 400.0]));
    let modules: Vec<_> = studio.app.doc().modules.iter().filter(|m| m.kind != GROUP_OUT).collect();
    let added: Vec<_> = modules[modules.len() - 2..].iter().map(|m| (m.kind.as_str(), m.name.as_str())).collect();
    assert_eq!(added, [("noot.vocalnoot", "AutoNoot 2"), ("noot.vocal", "VocalNoot 2")]);
}

#[test]
fn a_group_saved_before_a_singer_took_breaths_is_added_with_a_vocalnoot_that_takes_none() {
    use noot_modules::vocal;
    let mut studio = browsing();
    let (lead, singer) = (studio.add("noot.synth"), studio.add("noot.vocal"));
    studio.run(Action::Select(Selected::Module(lead)));
    studio.run(Action::SelectAlso(singer));
    studio.run(Action::GroupSelected);
    let Selected::Group(group) = studio.app.view.selected else { panic!("no group is selected") };
    studio.run(Action::RenameGroup { id: group, name: "Choir".into() });
    studio.run(Action::SaveGroup(group));
    studio.app.wait();

    // The file as it was written when a VocalNoot had twenty-four settings.
    let file = studio.folder.join("config/groups/Choir.nootgroup");
    let mut saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(saved["modules"][1]["kind"], "noot.vocal");
    saved["format"] = 9.into();
    saved["modules"][1]["params"].as_array_mut().unwrap().truncate(vocal::BREATHS);
    std::fs::write(&file, saved.to_string()).unwrap();

    use_item(&mut studio, "Choir", Target::Floor([600.0, 400.0]));
    let added = last_put_in(studio.app.doc()).clone();
    assert_eq!(added.params[vocal::BREATHS], 0.0, "its commas are silent, as they were");
    // A VocalNoot that is added new takes breaths.
    let new = studio.add("noot.vocal");
    assert_eq!(studio.app.doc().module(new).unwrap().params[vocal::BREATHS], 0.5);
}

#[test]
fn a_group_saved_before_the_drum_synth_had_ten_drums_is_added_with_a_kit_of_four_drums() {
    use noot_modules::drums;
    let mut studio = browsing();
    let (lead, kit) = (studio.add("noot.synth"), studio.add("noot.drums"));
    studio.run(Action::Select(Selected::Module(lead)));
    studio.run(Action::SelectAlso(kit));
    studio.run(Action::GroupSelected);
    let Selected::Group(group) = studio.app.view.selected else { panic!("no group is selected") };
    studio.run(Action::RenameGroup { id: group, name: "Rhythm".into() });
    studio.run(Action::SaveGroup(group));
    studio.app.wait();

    // The file as it was written when a drum synth had thirteen settings, with the kick
    // tuned down to 40 Hz.
    let file = studio.folder.join("config/groups/Rhythm.nootgroup");
    let mut saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(saved["modules"][1]["kind"], "noot.drums");
    let was = [40.0, 2.5, 350.0, 0.9, 185.0, 0.6, 180.0, 0.7, 7000.0, 50.0, 400.0, 0.5, -6.0];
    saved["format"] = 5.into();
    saved["modules"][1]["params"] = serde_json::json!(was);
    std::fs::write(&file, saved.to_string()).unwrap();

    use_item(&mut studio, "Rhythm", Target::Floor([600.0, 400.0]));
    let added = last_put_in(studio.app.doc()).clone();
    assert_eq!(added.params[..13], was);
    // A note between two of its four drums plays the drum below it, as it did.
    assert_eq!(added.params[drums::KIT], drums::FOUR_DRUMS);
    // A drum synth that is added new has all ten.
    let new = studio.add("noot.drums");
    assert_eq!(studio.app.doc().module(new).unwrap().params[drums::KIT], drums::TEN_DRUMS);
}

#[test]
fn a_saved_group_is_added_with_whose_part_each_of_its_modules_plays() {
    let mut studio = browsing();
    let (lead, bass) = (studio.add("noot.synth"), studio.add("noot.synth"));
    studio.run(Action::Select(Selected::Module(lead)));
    studio.run(Action::SelectAlso(bass));
    studio.run(Action::GroupSelected);
    let Selected::Group(group) = studio.app.view.selected else { panic!("no group is selected") };
    studio.run(Action::RenameGroup { id: group, name: "Stack".into() });
    let plain = studio.add("noot.synth");
    studio.run(Action::PutInGroup { id: plain, group: Some(group) });
    studio.run(Action::SetPlays { module: plain, plays: Plays::Nothing });
    studio.run(Action::SaveGroup(group));
    studio.app.wait();
    use_item(&mut studio, "Stack", Target::Floor([600.0, 400.0]));
    let Selected::Group(new) = studio.app.view.selected else { panic!("the group that was added is not selected") };
    let of = |studio: &Studio, group: Id| -> Vec<Plays> {
        studio.app.doc().members(group).map(|module| module.plays).collect()
    };
    assert_eq!(of(&studio, group), [Plays::Part(group), Plays::Part(group), Plays::Nothing]);
    assert_eq!(of(&studio, new), [Plays::Part(new), Plays::Part(new), Plays::Nothing], "the part of the new group");

    // A file from when a group said that its sources play all together: the second source
    // plays the part of the first.
    let file = studio.folder.join("config/groups/Stack.nootgroup");
    let mut saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    saved["format"] = 6.into();
    saved["groups"][0]["together"] = true.into();
    for module in saved["modules"].as_array_mut().unwrap() {
        module.as_object_mut().unwrap().remove("plays");
    }
    std::fs::write(&file, saved.to_string()).unwrap();
    use_item(&mut studio, "Stack", Target::Floor([600.0, 800.0]));
    let Selected::Group(old) = studio.app.view.selected else { panic!("the group that was added is not selected") };
    let first = studio.app.doc().members(old).next().unwrap().id;
    assert_eq!(of(&studio, old), [Plays::Own, Plays::Part(first), Plays::Part(first)]);
}

#[test]
fn a_saved_group_is_added_kept_open_only_if_it_was_saved_so() {
    let mut studio = browsing();
    let lead = studio.add("noot.synth");
    studio.run(Action::GroupSelected);
    let Selected::Group(group) = studio.app.view.selected else { panic!("no group is selected") };
    studio.run(Action::RenameGroup { id: group, name: "Solo".into() });
    studio.run(Action::KeepOpen { id: group, keep: true });
    studio.run(Action::SaveGroup(group));
    studio.app.wait();
    let added_kept_open = |studio: &mut Studio| {
        use_item(studio, "Solo", Target::Floor([600.0, 400.0]));
        let Selected::Group(new) = studio.app.view.selected else { panic!("the group that was added is not selected") };
        assert_ne!(new, group);
        studio.app.doc().group(new).unwrap().kept_open
    };
    assert!(added_kept_open(&mut studio));
    assert!(studio.app.doc().module(lead).is_some());

    // The file as it was written when a group said whether it was open. That is not read.
    let file = studio.folder.join("config/groups/Solo.nootgroup");
    let mut saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    saved["format"] = 3.into();
    saved["groups"][0].as_object_mut().unwrap().remove("kept_open");
    saved["groups"][0]["open"] = true.into();
    std::fs::write(&file, saved.to_string()).unwrap();
    assert!(!added_kept_open(&mut studio));
}

#[test]
fn a_file_that_is_not_a_group_is_not_listed_as_one() {
    let studio = browsing();
    std::fs::create_dir_all(studio.folder.join("config/groups")).unwrap();
    std::fs::write(studio.folder.join("config/groups/Broken.nootgroup"), "not a group").unwrap();
    let mut studio = Studio::in_folder(studio.folder);
    studio.run(Action::ShowBrowser(true));
    studio.app.wait();
    assert!(!studio.app.browser.items.iter().any(|item| item.kind == ItemKind::Group));
}
