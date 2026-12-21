//! Sound that comes in from the sound card: the settings page, and what is recorded.

mod common;

use common::Display;
use noot_app::{Action, Input, Selected, Tab};

#[test]
fn the_input_of_the_sound_card_is_chosen_on_the_settings_page() {
    let mut display = Display::new();
    display.run(Action::ShowTab(Tab::Settings));
    assert!(display.shows("Nothing comes in. A Sound card in module switches the input on when it is added."));
    let devices = display.all("No sound card");
    let input = devices.into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    display.click(input);
    assert_eq!(display.app.settings().audio.input, Input::Device("none".into()));
    assert!(display.shows("Listening to none. Gaps in what came in: 0"));

    let late = "A sound comes back in 21.3 ms after it was played, worked out from the block size. What is recorded is moved back by that.";
    assert!(display.shows(late));
    display.click_on("Measure with a click");
    assert!(display.app.measuring() && display.shows("Listening"));
}

#[test]
fn a_module_is_chosen_to_be_recorded_in_its_menu() {
    let mut display = Display::new();
    let sine = display.add("noot.sine", [300.0, 300.0]);
    display.run(Action::Select(Selected::Nothing));
    let at = display.find("Sine");
    display.right_click(at);
    display.click_on("Record it with the song");
    assert_eq!(display.app.records(), Some(sine));
    display.right_click(at);
    display.click_on("Do not record it with the song");
    assert_eq!(display.app.records(), None);
}

#[test]
fn punch_is_offered_in_the_song_where_a_sound_is_recorded_and_there_is_a_loop() {
    let mut display = Display::new();
    display.add("noot.in", [300.0, 300.0]);
    display.run(Action::ShowTab(Tab::Song));
    assert!(!display.shows("Punch"));
    display.run(Action::SetLoop { region: Some((0, 4 * noot_core::TICKS_PER_BEAT)), done: true });
    display.click_on("Punch");
    assert!(display.app.view.punch);
}

#[test]
fn an_empty_slot_of_a_sampler_is_recorded_into_from_its_row() {
    let mut display = Display::new();
    display.add("noot.in", [300.0, 300.0]);
    let sampler = display.add("noot.sampler", [300.0, 500.0]);
    display.click_on("Rec");
    assert!(display.app.recording_to_slot(sampler, 0));
    assert!(display.shows("Stop") && display.shows("Recording sound 0:00"));
}
