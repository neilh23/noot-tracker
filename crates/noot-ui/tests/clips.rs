//! The slots of a clip player in its panel.

mod common;

use common::Display;
use noot_app::{Action, Tab};
use noot_doc::{Id, Note};

/// A clip player with a clip of two seconds in its first slot.
fn with_a_clip() -> (Display, Id) {
    let mut display = Display::new();
    let player = display.add("noot.clip", [200.0, 200.0]);
    let path = display.folder.join("break.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut wav = hound::WavWriter::create(&path, spec).unwrap();
    (0..96_000).for_each(|n| wav.write_sample(0.5 * (n as f32 / 35.0).sin()).unwrap());
    wav.finalize().unwrap();
    display.run(Action::LoadSample { module: player, slot: 0, path });
    display.app.wait();
    display.settle();
    (display, player)
}

#[test]
fn a_slot_says_how_many_beats_its_clip_lasts_and_they_are_set_in_its_menu() {
    let (mut display, player) = with_a_clip();
    assert!(display.shows("4 beats") && display.shows("120.0 BPM"));
    assert!(!display.shows("BEATS 1"), "there is no knob for it as well");
    display.click_on("4 beats");
    assert!(display.shows("THE CLIP LASTS"));
    display.click_on("3 beats");
    assert_eq!(display.app.clip(player, 0).unwrap().beats, 3.0);
    assert!(display.shows("90.0 BPM"));
}

#[test]
fn a_button_beside_a_clip_makes_a_pattern_of_it() {
    let (mut display, player) = with_a_clip();
    display.click_on("Make pattern");
    let pattern = display.app.pattern().unwrap();
    assert_eq!((pattern.module, pattern.name.as_str(), pattern.rows), (player, "break", 16));
    assert_eq!(pattern.tracks[0].cells[&0].note, Note::On(60));
    assert_eq!(display.app.view.tab, Tab::Pattern);
}
