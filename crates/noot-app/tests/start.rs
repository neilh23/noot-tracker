//! Starting a project: the start screen and the templates it offers.

mod common;

use common::*;
use noot_app::{Action, EMPTY, TEMPLATES, Tab};

const STARTER_KIT: usize = 1;
const TRACKER_CLASSIC: usize = 2;

/// What "Create project" on the start screen does.
fn create(studio: &mut Studio, template: usize, name: &str) {
    studio.run(Action::CreateProject { template, name: name.into(), beside: false });
}

#[test]
fn new_opens_the_start_screen_with_the_starter_kit_chosen_and_changes_nothing() {
    let mut studio = Studio::new();
    assert_eq!(studio.app.view.start, None);
    studio.keys(&["Ctrl+N"]);
    assert_eq!(studio.app.view.start.map(|chosen| TEMPLATES[chosen].name), Some("Starter kit"));

    studio.run(Action::ChooseTemplate(EMPTY));
    assert_eq!(studio.app.view.start.map(|chosen| TEMPLATES[chosen].name), Some("Empty"));
    studio.run(Action::CloseStart);
    assert_eq!(studio.app.view.start, None);
    assert_eq!(studio.app.doc().modules.len(), 1, "closing it starts nothing");
}

#[test]
fn the_starter_kit_has_drums_a_bass_and_a_synth_wired_to_the_output_each_with_an_empty_pattern() {
    let mut studio = Studio::new();
    studio.run(Action::New);
    create(&mut studio, STARTER_KIT, "First song");
    let doc = studio.app.doc();
    let modules: Vec<_> = doc.modules.iter().map(|m| (m.name.as_str(), m.kind.as_str())).collect();
    assert_eq!(
        modules,
        [("Main out", "noot.out"), ("Drums", "noot.drums"), ("Bass", "noot.synth"), ("Synth", "noot.synth")]
    );
    let out = studio.main_out();
    for module in &doc.modules[1..] {
        assert!(doc.links.iter().any(|link| link.from == module.id && link.to == out), "{} is wired", module.name);
        let pattern = doc.pattern(module.pattern.expect("a pattern to play")).unwrap();
        assert_eq!((pattern.module, pattern.rows, pattern.rows_per_beat), (module.id, 64, 4), "four bars of 4/4");
        assert!(pattern.tracks.iter().all(|track| track.cells.is_empty()));
        assert_eq!(module.small.len(), 3, "three knobs on the box of {}", module.name);
    }
    assert_eq!((studio.app.name().as_str(), doc.tempo), ("First song", 124.0));
    assert!(!studio.app.dirty() && studio.app.undo_label().is_none(), "nothing to save or undo yet");
    assert_eq!(studio.app.view.start, None, "the start screen has gone");
}

#[test]
fn the_bass_of_the_starter_kit_is_a_synth_with_a_bass_sound_an_octave_down() {
    use noot_modules::synth::{CUTOFF, NO_OCTAVE, OCTAVE};
    let mut studio = Studio::new();
    create(&mut studio, STARTER_KIT, "");
    let doc = studio.app.doc();
    let (bass, synth) = (&doc.modules[2], &doc.modules[3]);
    assert_eq!((bass.name.as_str(), synth.name.as_str()), ("Bass", "Synth"));
    assert_eq!(bass.params[OCTAVE], NO_OCTAVE as f32 - 1.0);
    assert_eq!(synth.params[OCTAVE], NO_OCTAVE as f32, "the other synth is a lead, where it is played");
    assert!(bass.params[CUTOFF] < synth.params[CUTOFF], "and is the brighter of the two");
}

#[test]
fn a_note_typed_into_the_first_pattern_of_the_starter_kit_is_a_kick() {
    let mut studio = Studio::new();
    create(&mut studio, STARTER_KIT, "");
    studio.run(Action::ShowTab(Tab::Pattern));
    let drums = studio.app.doc().modules[1].id;
    assert_eq!(studio.app.pattern().unwrap().module, drums, "the pattern editor opens on the drums");

    studio.run(Action::EnterNote(0));
    studio.settle();
    studio.keys(&["Space"]);
    let sound = studio.sound(9600);
    assert!(peak(&sound) > 0.2, "the kick on the first row is heard: {}", peak(&sound));
    let rises = sound.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    assert!(rises < 30, "and it is a low thump, not a hiss: {rises} cycles in 200 ms");
}

#[test]
fn the_empty_template_has_only_the_output_and_a_project_with_no_name_is_untitled() {
    let mut studio = Studio::new();
    create(&mut studio, STARTER_KIT, "First song");
    create(&mut studio, EMPTY, "  ");
    let doc = studio.app.doc();
    assert_eq!(doc.modules.iter().map(|m| m.kind.as_str()).collect::<Vec<_>>(), ["noot.out"]);
    assert_eq!((studio.app.name().as_str(), doc.tempo, doc.patterns.len()), ("Untitled", 120.0, 0));
}

#[test]
fn the_tracker_classic_has_eight_sample_players_set_out_clear_of_each_other_to_the_left_of_the_output() {
    let mut studio = Studio::new();
    create(&mut studio, TRACKER_CLASSIC, "Mod");
    let doc = studio.app.doc();
    let players: Vec<_> = doc.modules.iter().filter(|m| m.kind == "noot.sampler").collect();
    assert_eq!(players.len(), 8);
    assert_eq!((players[0].name.as_str(), players[7].name.as_str()), ("Track 1", "Track 8"));
    assert_eq!((doc.links.len(), doc.patterns.len()), (8, 8));

    let out = doc.module(studio.main_out()).unwrap();
    // The box of a module is 164 wide and 103 high.
    let clear = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() >= 164.0 || (a[1] - b[1]).abs() >= 103.0;
    for (i, player) in players.iter().enumerate() {
        assert!(player.pos[0] + 164.0 < out.pos[0], "{} is to the left of the output", player.name);
        assert!(players[i + 1..].iter().all(|other| clear(player.pos, other.pos)), "{} overlaps another", player.name);
    }
    let middle = players.iter().map(|m| m.pos[1]).sum::<f32>() / 8.0;
    assert_eq!(middle, out.pos[1], "the output is level with the middle of them");
}

#[test]
fn the_samples_of_a_new_project_can_be_kept_in_a_folder_beside_it() {
    let mut studio = Studio::new();
    assert!(!studio.app.doc().samples_beside);
    studio.run(Action::CreateProject { template: STARTER_KIT, name: "Beside".into(), beside: true });
    assert!(studio.app.doc().samples_beside);
}

#[test]
fn opening_a_project_from_the_start_screen_closes_it() {
    let mut studio = Studio::new();
    studio.add("noot.synth");
    let file = studio.folder.join("Kept.noot");
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();
    studio.run(Action::New);
    assert_eq!(studio.app.settings().recent, std::slice::from_ref(&file), "it is in the list the start screen shows");

    studio.run(Action::Open(file));
    studio.app.wait();
    assert_eq!(studio.app.view.start, None);
    assert_eq!(studio.app.name(), "Kept");
}

#[test]
fn the_start_screen_can_be_switched_off_for_the_next_time_the_program_starts() {
    let mut studio = Studio::new();
    assert!(!studio.app.settings().skip_start, "it is shown unless it is switched off");
    studio.run(Action::SetStartAtLaunch(false));
    let next = Studio::in_folder(studio.folder.clone());
    assert!(next.app.settings().skip_start);
}

#[test]
fn the_loop_station_is_wired_up_and_has_a_view_to_play_it_from() {
    let mut studio = Studio::new();
    let station = TEMPLATES.iter().position(|template| template.name == "Loop station").unwrap();
    create(&mut studio, station, "Friday set");
    let doc = studio.app.doc().clone();
    let id = |name: &str| doc.modules.iter().find(|m| m.name == name).unwrap().id;
    let to = |from: &str, port: usize| {
        let links = doc.links.iter().filter(|link| (link.from, link.from_port) == (id(from), port));
        links.map(|link| (studio.app.name_of(link.to), link.to_port)).collect::<Vec<_>>()
    };
    assert_eq!(to("Sound in", 0), [("Looper".into(), 0)]);
    for slot in 0..8 {
        assert_eq!(to("Looper", slot), [("Routing".into(), slot)]);
    }
    let ways: Vec<_> = (0..4).flat_map(|way| to("Routing", way)).map(|(name, _)| name).collect();
    assert_eq!(ways, ["Echo", "Sweep", "Crush", "Master"]);
    let groups: Vec<&str> = doc.groups.iter().map(|group| group.name.as_str()).collect();
    assert_eq!(groups, ["Dub echo", "Filter sweep", "Crushed"]);
    assert_eq!(doc.desks[0].controllers.len(), 9);
    assert_eq!(studio.app.settings().audio.input, noot_app::Input::System, "the sound card input is on");
    assert!(studio.app.undo_label().is_none(), "nothing to undo yet");

    // A loop is heard through all of it.
    use noot_module_api::looper::{PLAY, RECORD};
    let audio = studio.app.settings().audio.clone();
    studio.run(Action::SetAudio(noot_app::AudioSettings { round_trip: Some(0.0), ..audio }));
    let tone: Vec<f32> = (0..96_000).map(|n| (n as f32 * 0.05).sin() * 0.3).collect();
    studio.run(Action::PressLoop { module: id("Looper"), slot: 2, button: RECORD });
    assert_eq!(peak(&studio.with(&tone)), 0.0, "what comes in is not heard by itself");
    studio.run(Action::PressLoop { module: id("Looper"), slot: 2, button: PLAY });
    let heard = peak(&studio.with(&vec![0.0; 24_000]));
    assert!((heard - 0.3).abs() < 0.02, "{heard}");
}
