//! The chord progression editor along the bottom of the song editor.

mod common;

use common::Display;
use egui::{Key, Pos2, pos2, vec2};
use noot_app::{Action, Audition, KeyFor, KeyPicker, Tab};
use noot_core::TICKS_PER_BEAT as BEAT;
use noot_doc::{Progression, ProgressionChord};
use noot_ui::timeline::HEADS;

const BAR: i64 = 4 * BEAT;

/// The song editor with the chord progression editor open under it, in a key or in none.
fn editor(key: Option<&str>) -> Display {
    let mut display = Display::new();
    display.run(Action::ShowTab(Tab::Song));
    if let Some(key) = key {
        display.run(Action::ShowKeyPicker(KeyFor::Song));
        let picker = display.app.key_picker.unwrap();
        display.run(Action::SetKeyPicker(KeyPicker { key: key.parse().unwrap(), ..picker }));
        display.run(Action::ChooseKey);
    }
    display.run(Action::ToggleChordEditor);
    display
}

/// A progression with a bar of each of these chords.
fn a_bar_each(name: &str, chords: &[&str]) -> Progression {
    let chords = chords.iter().map(|chord| ProgressionChord { chord: chord.parse().unwrap(), length: BAR });
    Progression { name: name.into(), chords: chords.collect() }
}

/// The chords that are being written, each with how many bars it lasts.
fn written(display: &Display) -> String {
    let chords = &display.app.view.progression.chords;
    chords.iter().map(|c| format!("{} {}", c.chord, c.length as f64 / BAR as f64)).collect::<Vec<_>>().join(", ")
}

/// The chord track of the song.
fn track(display: &Display) -> String {
    display.app.doc().chords.iter().map(|c| c.chord.to_string()).collect::<Vec<_>>().join(" ")
}

/// The place to type the next chord.
fn add_field(display: &Display) -> Pos2 {
    display.find("ADD A CHORD") + vec2(20.0, 26.0)
}

/// The copy of this text on the cards of the chords: under the name of the editor, and
/// left of the key.
fn on_cards(display: &Display, text: &str, which: usize) -> Pos2 {
    let (title, key) = (display.find("Chord progression editor"), display.find("Key and scale"));
    let on = display.all(text).into_iter().filter(|at| at.y > title.y + 16.0 && at.x > title.x - 80.0 && at.x < key.x);
    on.collect::<Vec<_>>()[which]
}

/// A button beside the name of the editor: its Save, not the Save of the project.
fn button(display: &Display, label: &str) -> Option<Pos2> {
    let title = display.find("Chord progression editor");
    display.all(label).into_iter().find(|at| (at.y - title.y).abs() < 10.0)
}

/// The button of a chord of the key: the copy of its name just under their heading.
fn in_key(display: &Display, heading: &str, name: &str) -> Pos2 {
    let heading = display.find(heading);
    let under = display.all(name).into_iter().find(|at| at.y > heading.y && at.y < heading.y + 60.0);
    under.unwrap_or_else(|| panic!("{name} is not a chord of the key"))
}

/// A chord on the circle of fifths: the copy of its name under the heading of the wheel.
fn on_wheel(display: &Display, name: &str) -> Pos2 {
    let heading = display.find("CIRCLE OF FIFTHS - CLICK TO ADD");
    let on = display.all(name).into_iter().find(|at| at.y > heading.y && at.x > heading.x - 120.0);
    on.unwrap_or_else(|| panic!("{name} is not on the wheel"))
}

/// The chord that is at the top of each ring of the wheel: of the major chords round the
/// outside, and of the minor chords inside them.
fn top_of_wheel(display: &Display) -> (String, String) {
    let top = |names: Vec<String>| {
        let highest = names.into_iter().min_by(|a, b| on_wheel(display, a).y.total_cmp(&on_wheel(display, b).y));
        highest.unwrap()
    };
    let notes = ["C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
    let drawn = |name: &String| display.shows(name);
    let major = notes.iter().flat_map(|n| [n.to_string(), sharp_or_flat(n)]).filter(drawn).collect();
    let minor = notes.iter().flat_map(|n| [format!("{n}m"), format!("{}m", sharp_or_flat(n))]).filter(drawn).collect();
    (top(major), top(minor))
}

/// The other name of a note that has two.
fn sharp_or_flat(note: &str) -> String {
    let other = [("Db", "C#"), ("Eb", "D#"), ("F#", "Gb"), ("Ab", "G#"), ("Bb", "A#")];
    other.iter().find(|(flat, _)| *flat == note).map_or(note, |(_, sharp)| sharp).to_string()
}

#[test]
fn the_chord_editor_opens_under_the_song_from_its_button() {
    let mut display = Display::new();
    display.run(Action::ShowTab(Tab::Song));
    assert!(!display.shows("Chord progression editor"));

    display.click_on("Chord editor");
    for part in ["Chord progression editor", "Progressions", "COMMON PROGRESSIONS", "Key and scale", "ADD A CHORD"] {
        assert!(display.shows(part), "{part}");
    }
    assert!(display.find("Chord progression editor").y > display.find("WHOLE SONG").y, "under the song");
    assert!(display.shows("No key yet") && display.shows("CHORDS IN C MAJOR - CLICK TO ADD"));

    display.click_on("Chord editor");
    assert!(!display.shows("Chord progression editor"));
}

#[test]
fn chords_are_typed_by_name_one_after_another() {
    let mut display = editor(Some("A minor"));
    display.click(add_field(&display));
    display.type_text("A minor");
    display.press(Key::Enter);
    display.type_text("Fmaj7");
    display.press(Key::Enter);
    display.type_text("E");
    display.press(Key::Enter);
    assert_eq!(written(&display), "Am 1, Fmaj7 1, E 1");

    // Each chord has a card: what it is, its notes, its numeral in the key.
    for words in ["minor triad", "A C E", "major seventh", "F A C E", "VImaj7", "E G# B", "3 bars"] {
        assert!(display.shows(words), "{words}");
    }
    assert!(display.shows("outside the key"), "E major has a G#, which A minor has not");
    assert!(display.shows("As numerals: i - VImaj7 - V"));
}

#[test]
fn a_name_that_is_not_a_chord_adds_nothing_and_the_status_line_says_how_a_chord_is_typed() {
    let mut display = editor(None);
    display.click(add_field(&display));
    display.type_text("wobbly");
    display.press(Key::Enter);
    assert_eq!(written(&display), "");
    assert!(display.shows("\"wobbly\" is not a chord. A chord is typed as E major, C minor 7, Cm7, F add6 or G/B"));
}

#[test]
fn a_click_on_a_chord_of_the_key_puts_it_on_the_end() {
    let mut display = editor(Some("D Dorian"));
    let heading = "CHORDS IN D DORIAN - CLICK TO ADD";
    assert!(display.shows(heading));
    // Dorian has a major chord on its fourth note, where minor has a minor one.
    for (numeral, name) in
        [("i", "Dm"), ("ii", "Em"), ("III", "F"), ("IV", "G"), ("v", "Am"), ("vi°", "Bdim"), ("VII", "C")]
    {
        let chord = in_key(&display, heading, name);
        let above = display.all(numeral).into_iter().any(|at| (at.x - chord.x).abs() < 4.0 && at.y < chord.y);
        assert!(above, "{numeral} is over {name}");
    }
    display.click(in_key(&display, heading, "Dm"));
    display.click(in_key(&display, heading, "G"));
    assert_eq!(written(&display), "Dm 1, G 1");
}

#[test]
fn the_wheel_is_turned_so_that_the_home_chord_of_the_key_is_at_the_top() {
    let display = editor(None);
    assert_eq!(top_of_wheel(&display), ("C".to_string(), "Am".to_string()), "C in a song with no key");
    assert!(display.shows("C is at the top."));
    // A fifth up each step round to the right.
    assert!(
        on_wheel(&display, "G").x > on_wheel(&display, "C").x && on_wheel(&display, "F").x < on_wheel(&display, "C").x
    );
    assert!(on_wheel(&display, "G").x < on_wheel(&display, "D").x);

    let display = editor(Some("D major"));
    assert_eq!(top_of_wheel(&display), ("D".to_string(), "Bm".to_string()));

    // The home chord of a minor key is one of the minor chords, inside.
    let display = editor(Some("E minor"));
    assert_eq!(top_of_wheel(&display), ("G".to_string(), "Em".to_string()));
    assert!(display.shows("Em is at the top."));

    let display = editor(Some("E Phrygian dominant"));
    assert_eq!(top_of_wheel(&display).0, "E");
}

#[test]
fn a_click_on_the_wheel_puts_that_chord_on_the_end() {
    let mut display = editor(Some("A minor"));
    display.click(on_wheel(&display, "Am"));
    display.click(on_wheel(&display, "G"));
    display.click(on_wheel(&display, "F#m"));
    assert_eq!(written(&display), "Am 1, G 1, F#m 1");
}

#[test]
fn a_chord_is_made_longer_and_shorter_by_half_a_bar_and_taken_out() {
    let mut display = editor(None);
    display.run(Action::SetProgression(a_bar_each("", &["Am", "F"])));
    display.click(on_cards(&display, "+", 0));
    assert_eq!(written(&display), "Am 1.5, F 1");
    assert!(display.shows("1.5") && display.shows("2.5 bars"));

    for _ in 0..3 {
        display.click(on_cards(&display, "-", 1));
    }
    assert_eq!(written(&display), "Am 1.5, F 0.5", "no shorter than half a bar");

    display.click(on_cards(&display, "x", 0));
    assert_eq!(written(&display), "F 0.5");
}

#[test]
fn a_common_progression_is_taken_up_in_the_key_and_kept_with_the_project() {
    let mut display = editor(Some("B minor"));
    assert!(display.shows("i - VI - III - VII"), "the numerals of Minor pop are beside it");
    display.click_on("Minor pop");
    assert_eq!(written(&display), "Bm 1, G 1, D 1, A 1");
    assert!(display.shows("None yet") && button(&display, "Delete").is_none());

    display.click(button(&display, "Save").unwrap());
    assert_eq!(display.app.doc().progressions, [a_bar_each("Minor pop", &["Bm", "G", "D", "A"])]);
    assert!(display.shows("Bm G D A") && !display.shows("None yet"), "it is listed with its chords");
    assert!(button(&display, "Delete").is_some(), "one that is saved can be deleted");

    // Under another name it is another progression. The one that was saved is taken up again
    // with a click.
    let name = display.all("Minor pop").into_iter().find(|at| at.x > display.find("Chord progression editor").x);
    display.click(name.unwrap());
    display.press_with(common::CTRL, Key::A);
    display.type_text("Verse");
    display.press(Key::Enter);
    display.click(on_cards(&display, "x", 0));
    display.click(button(&display, "Save").unwrap());
    assert_eq!(display.app.doc().progressions.len(), 2);
    assert!(display.shows("G D A"));
    display.click_on("Bm G D A");
    assert_eq!(written(&display), "Bm 1, G 1, D 1, A 1");

    display.click(button(&display, "Delete").unwrap());
    assert_eq!(display.app.doc().progressions, [a_bar_each("Verse", &["G", "D", "A"])]);
}

#[test]
fn the_progression_is_played_and_stopped_from_its_button() {
    let mut display = editor(None);
    display.run(Action::SetProgression(a_bar_each("", &["Am", "F"])));
    display.click_on("Play progression");
    assert_eq!(display.app.auditioning().map(|(of, _)| of.clone()), Some(Audition::Progression));
    assert!(display.shows("Stop") && !display.shows("Play progression"));

    display.click_on("Stop");
    assert_eq!(display.app.auditioning(), None);
    assert!(display.shows("Play progression"));
}

#[test]
fn the_progression_goes_into_the_song_at_the_cursor_with_a_click() {
    let mut display = editor(None);
    for (bar, name) in ["Am", "F", "C", "G"].iter().enumerate() {
        display.run(Action::AddChord { start: bar as i64 * BAR, length: BAR, chord: name.parse().unwrap() });
    }
    display.run(Action::SetProgression(a_bar_each("Lift", &["Dm", "E"])));
    display.run(Action::SetSongCursor(2 * BAR));
    display.click_on("Put in the song at bar 3.1");
    assert_eq!(track(&display), "Am F Dm E");
    assert!(display.shows("Lift: on the chord track from bar 3"));
}

#[test]
fn the_progression_is_dragged_from_the_editor_to_a_bar_of_the_song() {
    let mut display = editor(None);
    display.run(Action::SetProgression(a_bar_each("Lift", &["Dm", "E"])));
    // The empty song is drawn 16 bars wide.
    let view = &display.screen.timeline;
    let bar_5 = pos2(HEADS + (4.0 * 4.0 - view.first) * view.beat + 3.0, display.find("CHORDS").y);
    display.drag(display.find("Put in the song at bar 1.1"), bar_5);
    let chords: Vec<(String, i64)> =
        display.app.doc().chords.iter().map(|c| (c.chord.to_string(), c.start / BAR + 1)).collect();
    assert_eq!(chords, [("Dm".to_string(), 5), ("E".to_string(), 6)]);

    // Let go anywhere else, it goes nowhere.
    display.drag(display.find("Put in the song at bar 1.1"), display.find("ADD A CHORD"));
    assert_eq!(display.app.doc().chords.len(), 2);
}
