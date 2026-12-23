//! The launcher on the screen: its slots, its scenes and the panel beside them.

mod common;

use common::Display;
use egui::{Key, Pos2, pos2};
use noot_app::{Action, AudioSettings, Cue, Headphones, Selected};
use noot_doc::{FollowOn, FollowTo, Id};

const BAR: usize = 96_000;

/// Two synths, each with two patterns of a bar, and a scene for each pair of patterns.
fn stage() -> (Display, [Id; 2]) {
    let mut display = Display::new();
    let lanes = [("Lead", 100.0), ("Low", 300.0)].map(|(name, y)| {
        let synth = display.add("noot.synth", [300.0, y]);
        display.run(Action::RenameModule { id: synth, name: name.into() });
        for number in 1..=2 {
            display.run(Action::AddPattern(synth));
            display.run(Action::RenamePattern(format!("{name} {number}")));
            display.run(Action::SetRows(16));
            display.run(Action::EnterNote(0));
        }
        synth
    });
    display.run(Action::ShowLauncher(true));
    display.click_on("+ Add scene");
    display.click_on("+ Add scene");
    // The sound card runs all the time: the engine has what was written.
    play(&mut display, 4800);
    (display, lanes)
}

/// The place of these words that is the furthest to the left: the grid, and not the panel.
fn in_grid(display: &Display, words: &str) -> Pos2 {
    display.all(words).into_iter().min_by(|a, b| a.x.total_cmp(&b.x)).unwrap()
}

fn scene(display: &Display, n: usize) -> Id {
    display.app.doc().launcher.scenes[n].id
}

/// Plays on and draws again, as often as the screen is drawn.
fn play(display: &mut Display, frames: usize) {
    (0..frames / 2400).for_each(|_| display.play_on(2400));
    display.settle();
}

fn plays(display: &Display, lane: Id) -> Option<Id> {
    display.app.lane_now(lane).plays.map(|playing| playing.scene)
}

#[test]
fn the_song_editor_goes_between_the_timeline_and_the_launcher() {
    let (mut display, _) = stage();
    assert!(display.shows("2 scenes - 2 lanes") && display.shows("SCENES"));
    display.click_on("Timeline");
    assert!(display.shows("Chord editor") && !display.shows("SCENES"));
    display.click_on("Launcher");
    assert!(display.shows("SCENES") && !display.shows("Chord editor"));
}

#[test]
fn a_click_on_a_slot_starts_it_and_the_button_under_the_lane_stops_it() {
    let (mut display, [lead, low]) = stage();
    let slot = display.find("Lead 1");
    display.click(slot);
    play(&mut display, BAR / 4);
    assert_eq!((plays(&display, lead), plays(&display, low)), (Some(scene(&display, 0)), None));
    assert!(display.shows("round 1"));
    display.click(in_grid(&display, "Lead 2"));
    // A little into the third beat of the bar.
    play(&mut display, BAR / 4 + 4800);
    assert!(display.shows("Starts in 2 beats"));
    play(&mut display, BAR);
    assert_eq!(plays(&display, lead), Some(scene(&display, 1)));

    display.click(in_grid(&display, "Stop"));
    play(&mut display, 4800);
    assert!(display.shows("Stops in 2 beats"), "it stops on the bar");
    play(&mut display, BAR);
    assert_eq!(plays(&display, lead), None);
}

#[test]
fn the_button_of_a_scene_starts_its_row_and_stop_all_stops_every_lane() {
    let (mut display, lanes) = stage();
    // The button is at the right end of the head of the row.
    let name = display.find("Scene 2");
    display.click(pos2(162.0, name.y + 8.0));
    play(&mut display, BAR / 4);
    assert_eq!(lanes.map(|lane| plays(&display, lane)), [Some(scene(&display, 1)); 2]);
    display.click_on("Stop all");
    play(&mut display, BAR);
    assert_eq!(lanes.map(|lane| plays(&display, lane)), [None; 2]);
}

#[test]
fn a_right_click_chooses_a_slot_and_the_panel_changes_it() {
    let (mut display, [lead, _]) = stage();
    display.right_click(display.find("Lead 1"));
    assert!(!display.app.launching() && display.shows("SLOT OF LEAD"));
    let slot = |display: &Display| display.app.doc().launcher.slot(scene(display, 0), lead).copied();
    display.click_on("Random slot");
    assert_eq!(slot(&display).unwrap().follow, Some(FollowOn { after: 4, to: FollowTo::RandomSlot }));
    assert!(display.shows("x4 then random"));
    // The other pattern of the lane, in the list of the panel.
    let in_panel = display.all("Lead 2").into_iter().max_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    display.click(in_panel);
    let name = display.app.doc().pattern(slot(&display).unwrap().pattern).unwrap().name.clone();
    assert_eq!(name, "Lead 2");
    // "Empty" is in the panel, over the patterns of the lane.
    display.click_on("Empty");
    assert_eq!(slot(&display), None);
}

#[test]
fn open_pattern_in_the_panel_of_a_slot_shows_the_pattern_of_the_slot_in_the_pattern_editor() {
    let (mut display, _) = stage();
    // The pattern in the editor is the one that was made last: the second one of Low.
    display.right_click(display.find("Lead 1"));
    display.click_on("Open pattern");
    assert_eq!(display.app.view.tab, noot_app::Tab::Pattern);
    assert_eq!(display.app.pattern().unwrap().name, "Lead 1");
}

#[test]
fn the_keys_of_the_launcher_start_and_stop_what_is_chosen() {
    let (mut display, lanes) = stage();
    display.press(Key::ArrowDown);
    display.press(Key::Enter);
    play(&mut display, BAR / 4);
    assert_eq!(plays(&display, lanes[0]), Some(scene(&display, 0)));
    display.press(Key::S);
    play(&mut display, BAR);
    assert_eq!(plays(&display, lanes[0]), None);
}

#[test]
fn a_lane_has_the_name_of_its_module_with_mute_and_solo() {
    let (mut display, [lead, _]) = stage();
    let name = display.find("Lead");
    display.click(name);
    assert_eq!(display.app.view.selected, Selected::Module(lead));
    display.click(in_grid(&display, "M"));
    assert!(display.app.doc().module(lead).unwrap().mute);
}

#[test]
fn a_slot_or_a_scene_is_listened_to_on_the_headphones_from_the_panel_or_with_h() {
    let (mut display, [lead, _]) = stage();
    let slot = in_grid(&display, "Lead 1");
    display.right_click(slot);
    assert!(!display.shows("Listen"), "there are no headphones");
    display.press(Key::H);
    assert!(display.app.status.starts_with("First choose the headphones"), "{}", display.app.status);

    let audio = display.app.settings().audio.clone();
    display.run(Action::SetAudio(AudioSettings { headphones: Headphones::Split, ..audio }));
    play(&mut display, 4800);
    display.click_on("Listen");
    let (one, all) = (Cue::Slot { scene: scene(&display, 0), part: lead }, Cue::Scene(scene(&display, 0)));
    assert_eq!(display.app.listening(), Some(one));
    assert_eq!(plays(&display, lead), None, "it is not started for the audience");
    display.click_on("Stop listening");
    assert_eq!(display.app.listening(), None);
    display.click_on("Listen to scene");
    assert_eq!(display.app.listening(), Some(all));
    display.press(Key::H);
    assert_eq!(display.app.listening(), Some(one));
}

#[test]
fn record_in_the_launcher_asks_before_it_clears_the_song() {
    let (mut display, _) = stage();
    let pattern = display.app.doc().patterns[0].id;
    display.run(Action::AddBlock { pattern, start: 0 });
    let blocks = |display: &Display| display.app.doc().lanes.iter().map(|lane| lane.blocks.len()).sum::<usize>();

    // F10 is the record button. The song has a block, so the program asks first.
    display.press(Key::F10);
    assert!(display.shows("Clear the song and record a new one?"));
    assert_eq!(display.misfits(), Vec::<String>::new(), "the question fits in its window");
    assert!(!display.app.view.record && blocks(&display) == 1, "nothing is done until it is answered");
    display.click_on("Keep the song");
    assert!(!display.shows("Clear the song and record a new one?"));
    assert!(!display.app.view.record && blocks(&display) == 1);

    display.press(Key::F10);
    display.click_on("Clear the song and record");
    assert!(display.app.view.record && blocks(&display) == 0);
    assert!(display.starting("Record is on. Start a slot").0.contains("the song is written from bar 1"));
}
