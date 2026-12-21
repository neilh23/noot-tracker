//! The render dialog: from the song to a sound file, or into a sample slot.

mod common;

use common::{CTRL, Display};
use egui::{Key, Pos2, vec2};
use noot_app::{Action, Depth, Format, Range, Selected, Tab};
use noot_core::TICKS_PER_BEAT as BEAT;

/// A project saved as Tune. Its song is one block of 4 bars, which is 8 seconds, and a sine
/// holds one note all through it. The block is left selected.
fn tune() -> Display {
    let mut display = Display::new();
    let sine = display.add("noot.sine", [200.0, 200.0]);
    display.run(Action::AddLink { from: sine, to: display.main_out() });
    display.run(Action::AddPattern(sine));
    display.run(Action::EnterNote(0));
    let pattern = display.app.doc().patterns[0].id;
    display.run(Action::ShowTab(Tab::Song));
    display.run(Action::AddBlock { pattern, start: 0 });
    display.run(Action::SaveAs(display.folder.join("Tune.noot")));
    display.app.wait();
    display.settle();
    display
}

/// The copy of this text that is lowest on the screen: the one in the dialog, when the top
/// bar has the same word.
fn lowest(display: &Display, text: &str) -> Pos2 {
    display.all(text).into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap_or_else(|| panic!("no \"{text}\""))
}

#[test]
fn ctrl_r_or_the_render_button_opens_the_dialog_and_escape_closes_it() {
    let mut display = tune();
    display.press_with(CTRL, Key::R);
    assert!(display.shows("Render song"));
    assert_eq!(display.count("1.1 to 5.1, 0:08"), 2, "the whole song, and the selected block, are bars 1 to 4");
    assert!(display.shows("the song has no loop"));
    assert!(display.shows(&display.folder.join("renders/Tune.wav").display().to_string()));
    assert!(display.shows("One file, up to 0:16 long, up to 4.6 MB"), "8 seconds of song and 8 to ring out");

    display.press(Key::Escape);
    assert!(!display.shows("Render song"));
    display.click_on("Render");
    assert!(display.shows("Render song"));
    display.click_on("Cancel");
    assert!(!display.shows("Render song"));
}

#[test]
fn the_dialog_offers_what_each_file_type_can_hold() {
    let mut display = tune();
    display.run(Action::ShowRender);
    display.click_on("32 bit float");
    assert_eq!(display.app.render.options.depth, Depth::Float32);

    display.click_on(".flac");
    assert_eq!(display.app.render.options.format, Format::Flac);
    assert!(!display.shows("32 bit float"), "a flac file holds whole numbers only");
    assert_eq!(display.app.render.options.depth, Depth::Bits24);
    assert!(display.shows(&display.folder.join("renders/Tune.flac").display().to_string()));
    assert!(display.shows("One file, up to 0:16 long, less than 4.6 MB"));

    display.click_on("16 bit");
    display.click_on("44100 Hz");
    assert_eq!((display.app.render.options.depth, display.app.render.options.rate), (Depth::Bits16, 44_100));

    display.click_on(".ogg");
    assert!(!display.shows("Bit depth") && !display.shows("16 bit"), "an ogg file has no bit depth");
    assert!(display.shows("One file, up to 0:16 long, about 0.3 MB"));
}

#[test]
fn stems_are_chosen_in_the_dialog_which_names_them_and_their_folder() {
    let mut display = tune();
    display.press_with(CTRL, Key::R);
    display.click_on("Stems: a file for each module that makes a sound, or for each group");
    assert!(display.app.render.options.stems);
    assert!(display.shows(&display.folder.join("renders/Tune stems").display().to_string()));
    assert!(display.shows("Sine") && display.shows("Up to 1 file, up to 0:16 long, up to 4.6 MB"));
    let at = lowest(&display, "Render into a sample slot");
    display.click(at);
    assert!(display.app.render.open, "a slot takes one sound, and not several");
    display.press(Key::Enter);
    display.app.wait();
    display.settle();
    assert!(display.folder.join("renders/Tune stems/Sine.wav").exists());
}

#[test]
fn a_range_with_nothing_in_it_cannot_be_chosen() {
    let mut display = tune();
    display.run(Action::ShowRender);
    display.click_on("Loop region");
    assert_eq!(display.app.render.options.range, Range::Song, "there is no loop");
    display.click_on("Selection");
    assert_eq!(display.app.render.options.range, Range::Selection, "the block is selected");

    display.run(Action::CloseRender);
    display.run(Action::SetLoop { region: Some((4 * BEAT, 8 * BEAT)), done: true });
    display.run(Action::ShowRender);
    assert!(display.shows("2.1 to 3.1, 0:02"));
    display.click_on("Loop region");
    assert_eq!(display.app.render.options.range, Range::Loop);
}

#[test]
fn a_seamless_loop_is_not_faded_out_or_trimmed() {
    let mut display = tune();
    display.run(Action::ShowRender);
    display.click_on("With fade-out, to silence over those 8.0 s");
    assert!(display.app.render.options.fade);

    display.click_on("Seamless loop: mix the tail of the end into the start");
    assert!(display.app.render.options.seamless);
    display.click_on("Trim silence from the end");
    display.click_on("With fade-out, to silence over those 8.0 s");
    let options = &display.app.render.options;
    assert!(options.trim && options.fade, "the two switches are greyed out and do nothing");
    assert!(display.shows("One file, up to 0:08 long, up to 2.3 MB"), "the file is exactly as long as the range");
}

#[test]
fn enter_renders_the_file_and_the_status_bar_says_how_it_came_out() {
    let mut display = tune();
    display.run(Action::ShowRender);
    display.press(Key::Enter);
    display.app.wait();
    display.settle();
    assert!(!display.shows("Render song"));
    assert!(display.folder.join("renders/Tune.wav").exists());
    assert!(display.shows("Rendered Tune.wav: 0:09 long, peak -6.0 dB"));
}

#[test]
fn a_render_that_is_going_on_shows_how_far_it_has_got_and_can_be_stopped() {
    let mut display = tune();
    // A song long enough that its render is still going on a few frames later.
    let pattern = display.app.doc().patterns[0].id;
    display.run(Action::AddBlock { pattern, start: 800 * BEAT });
    display.run(Action::ShowRender);
    display.click(lowest(&display, "Render"));
    assert!(display.shows("Rendering") && !display.shows("Render song"));

    display.click_on("Stop");
    display.app.wait();
    display.settle();
    assert!(!display.shows("Rendering"));
    assert!(display.shows("The render was stopped, so Tune.wav was not made"));
    assert!(!display.folder.join("renders/Tune.wav").exists());
}

#[test]
fn the_file_is_named_in_the_file_list_and_its_ending_chooses_the_file_type() {
    let mut display = tune();
    display.run(Action::ShowRender);
    display.click_on("Browse");
    assert!(display.shows("Render to"));

    display.click(display.find("Name") + vec2(80.0, 0.0));
    display.type_text("first take.flac");
    display.click(display.beside("Name", "Choose"));
    assert!(display.shows("Render song"), "back in the render dialog");
    assert!(display.shows(&display.folder.join("first take.flac").display().to_string()));
    assert_eq!(display.app.render.options.format, Format::Flac);
}

#[test]
fn the_selection_is_rendered_into_a_sample_slot_from_the_dialog() {
    let mut display = tune();
    display.run(Action::ShowRender);
    display.click_on("Selection");
    display.click_on("Render into a sample slot");
    display.app.wait();
    display.settle();

    let Selected::Module(player) = display.app.view.selected else { panic!("{}", display.app.status) };
    let player = display.app.doc().module(player).unwrap();
    assert_eq!(player.samples[0].as_ref().unwrap().name, "Tune Pattern 1");
    assert!(display.shows("Render Tune Pattern 1 into Sample player"), "the status bar says what was done");
}
