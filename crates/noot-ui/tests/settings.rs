//! The settings page.

mod common;

use common::Display;
use noot_app::{Action, Audio, AudioSettings, AudioState, LiveInput, Midi, ModuleFile, Sound, Tab};
use std::sync::{Arc, Mutex};

/// A sound card that has dropped out three times.
struct Struggling;

impl Audio for Struggling {
    fn devices(&self) -> Vec<(String, String)> {
        vec![("hw:0".into(), "Built-in audio".into())]
    }

    fn inputs(&self) -> Vec<(String, String)> {
        vec![("hw:1".into(), "Microphone".into())]
    }

    fn start(&mut self, _: &AudioSettings, _: Sound) -> Result<(), String> {
        Ok(())
    }

    fn state(&self) -> AudioState {
        AudioState { device: "hw:0".into(), block: 64, load: 0.4, dropouts: 3, realtime: true, ..Default::default() }
    }
}

const ADVICE: &str = "The sound has dropped out at this block size on this machine. A larger block is safer.";

#[test]
fn a_block_size_that_drops_out_is_pointed_out() {
    let mut display = Display::on(Box::new(Struggling));
    display.run(Action::ShowTab(Tab::Settings));
    assert!(display.shows("Dropouts: 3") && display.shows(ADVICE));
    assert!(display.shows("Built-in audio"), "the sound card's outputs are listed by name");

    let mut display = Display::new();
    display.run(Action::ShowTab(Tab::Settings));
    assert!(display.shows("Dropouts: 0") && !display.shows(ADVICE));
}

#[test]
fn the_block_size_is_chosen_and_the_page_says_what_delay_it_gives() {
    let mut display = Display::new();
    display.run(Action::ShowTab(Tab::Settings));
    assert!(display.shows("A block of 256 frames at 48 kHz lasts 5.3 ms. That is the delay this setting adds."));

    display.click_on("512");
    assert_eq!(display.app.settings().audio.frames, 512);
    assert!(display.shows("A block of 512 frames at 48 kHz lasts 10.7 ms. That is the delay this setting adds."));
}

#[test]
fn the_sample_rate_is_chosen() {
    let mut display = Display::new();
    display.run(Action::ShowTab(Tab::Settings));
    display.click_on("44.1 kHz");
    assert_eq!(display.app.settings().audio.rate, 44_100);
}

#[test]
fn samples_are_kept_in_the_project_file_unless_the_project_says_beside_it() {
    let mut display = Display::new();
    display.run(Action::ShowTab(Tab::Settings));
    assert!(!display.app.doc().samples_beside);
    display.turn_to("PROJECT");
    display.click_on("In a folder beside it");
    assert!(display.app.doc().samples_beside);
}

#[test]
fn the_dark_theme_is_chosen_from_the_top_bar_and_remembered() {
    let mut display = Display::new();
    display.click_on("Dark");
    assert!(display.app.settings().dark);
    let settings = std::fs::read_to_string(display.folder.join("config/settings.json")).unwrap();
    assert!(settings.contains("\"dark\": true") || settings.contains("\"dark\":true"), "{settings}");
}

/// The MIDI inputs that are plugged in, for a test to say.
#[derive(Clone, Default)]
struct Keyboards(Arc<Mutex<Vec<String>>>);

impl Midi for Keyboards {
    fn inputs(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }

    fn listen(&mut self, _: &[String], _: &Arc<LiveInput>) -> Vec<(String, String)> {
        Vec::new()
    }

    /// One synth is always plugged in.
    fn outputs(&self) -> Vec<String> {
        vec!["Rack synth".into()]
    }

    fn send_to(&mut self, _: &[String], _: &Arc<LiveInput>) -> Vec<(String, String)> {
        Vec::new()
    }

    fn send_back(&mut self, _: &[String], _: &[[u8; 3]]) {}
}

/// The settings page of a program that has these MIDI inputs plugged in.
fn with_keyboards(names: &[&str]) -> (Display, Keyboards) {
    let mut display = Display::new();
    let keyboards = Keyboards(Arc::new(Mutex::new(names.iter().map(|name| name.to_string()).collect())));
    display.app.set_midi(Box::new(keyboards.clone()));
    display.run(Action::ShowTab(Tab::Settings));
    (display, keyboards)
}

#[test]
fn the_midi_inputs_are_listed_and_a_click_on_one_listens_to_it_or_stops() {
    let (mut display, _) = with_keyboards(&["Keys 49", "Pads"]);
    assert!(display.shows("MIDI IN") && display.shows("Keys 49") && display.shows("Pads"));
    assert!(display.shows("A keyboard that is listened to plays the module the note keys play."));

    display.click_on("Pads");
    assert_eq!(display.app.settings().midi.inputs, ["Pads"]);
    assert!(display.shows("Pads plays the module the note keys play"));

    display.click_on("Pads");
    assert!(display.app.settings().midi.inputs.is_empty());
    assert!(display.shows("Pads is not listened to any more"));
}

#[test]
fn the_midi_outputs_are_listed_and_a_click_on_one_sends_to_it_or_stops() {
    let (mut display, _) = with_keyboards(&["Keys 49"]);
    assert!(display.shows("MIDI OUT") && display.shows("Rack synth"));
    let what_it_does =
        "An output that is sent to plays the notes of every MIDI out module, on the channel of the module.";
    assert!(display.shows(what_it_does));

    display.turn_to("MIDI OUT");
    display.click_on("Rack synth");
    assert_eq!(display.app.settings().midi.outputs, ["Rack synth"]);
    assert!(display.shows("Rack synth is sent what the MIDI out modules are played"));

    display.click_on("Rack synth");
    assert!(display.app.settings().midi.outputs.is_empty());
    assert!(display.shows("Rack synth is not sent to any more"));
}

#[test]
fn the_page_says_so_when_there_is_no_midi_output() {
    let mut display = Display::new();
    display.run(Action::ShowTab(Tab::Settings));
    assert!(display.shows("No MIDI output was found. Plug one in, and open this page again."));
}

#[test]
fn the_page_says_so_when_there_is_no_midi_input() {
    let (display, _) = with_keyboards(&[]);
    assert!(display.shows("No MIDI input was found. Plug one in, and open this page again."));
}

#[test]
fn a_chosen_midi_input_that_has_been_unplugged_stays_in_the_list_and_says_so() {
    let (mut display, keyboards) = with_keyboards(&["Keys 49"]);
    display.click_on("Keys 49");
    keyboards.0.lock().unwrap().clear();
    // The inputs are looked for when the page is opened.
    display.run(Action::ShowTab(Tab::Modules));
    display.run(Action::ShowTab(Tab::Settings));
    assert!(display.shows("Keys 49 - not plugged in"));

    display.click_on("Keys 49 - not plugged in");
    assert!(display.shows("No MIDI input was found. Plug one in, and open this page again."));
}

#[test]
fn how_a_midi_note_is_timed_is_chosen_and_the_page_says_what_each_way_does() {
    let (mut display, _) = with_keyboards(&["Keys 49"]);
    assert!(display.shows("A note is heard when the next block starts: up to 5.3 ms after its key."));

    display.click_on("Evenly");
    assert!(display.app.settings().midi.even);
    assert!(display.shows("Every note is heard 5.3 ms after its key: one block, to the frame."));
    assert!(display.shows("Every MIDI note is heard exactly one block after it is played"), "the status says so too");

    display.click_on("At once");
    assert!(!display.app.settings().midi.even);
}

#[test]
fn the_tempo_can_be_that_of_a_midi_clock_which_the_display_at_the_top_then_shows() {
    let (mut display, _) = with_keyboards(&["Drum machine"]);
    assert!(display.shows("TEMPO") && !display.shows("CLOCK IN"));
    display.click_on("Of the MIDI clock");
    assert!(display.app.settings().midi.follow_clock);
    assert!(display.shows("The other machine starts and stops this one. No clock has come in yet."));
}

#[test]
fn a_clock_is_sent_to_the_midi_outputs_when_that_is_chosen() {
    let (mut display, _) = with_keyboards(&[]);
    assert!(!display.app.settings().midi.send_clock);
    display.turn_to("MIDI OUT");
    display.click_on("Sent");
    assert!(display.app.settings().midi.send_clock);
    assert!(display.shows("The MIDI outputs are sent a clock"));
}

#[test]
fn the_modules_folder_is_shown_with_its_files_and_is_read_again_by_a_button() {
    let mut display = Display::new();
    let sine = noot_modules::MODULES.iter().filter(|module| module.descriptor.id.as_str() == "noot.sine");
    let sine: &[_] = Vec::leak(sine.copied().collect());
    let files = vec![
        ModuleFile { path: "/modules/libsine.so".into(), modules: Ok(sine) },
        ModuleFile { path: "/modules/libold.so".into(), modules: Err("it crashes when it is loaded".into()) },
    ];
    let read = Arc::new(move |_: &std::path::Path| files.clone());
    display.app.set_module_files(noot_modules::MODULES.to_vec(), Vec::new(), read);
    display.run(Action::ShowTab(Tab::Settings));
    assert!(display.shows(&display.app.modules_folder().display().to_string()));
    display.turn_to("MODULES FOLDER");
    display.click_on("Read it again");
    display.app.wait();
    display.settle();
    assert!(display.shows("libsine.so - Sine"));
    assert!(display.shows("libold.so - not used: it crashes when it is loaded"));
}

#[test]
fn more_processor_cores_can_make_the_sound() {
    let mut display = Display::new();
    display.run(Action::ShowTab(Tab::Settings));
    assert_eq!(display.app.settings().audio.cores, 1);
    display.click_on("Four");
    assert_eq!(display.app.settings().audio.cores, 4);
    assert!(display.shows("The sound card was started again"));
}
