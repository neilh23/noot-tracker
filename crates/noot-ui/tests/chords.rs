//! The chord track of the song editor, and the key picker.

mod common;

use common::{CTRL, Display};
use egui::{Key, Pos2, pos2};
use noot_app::{Action, KeyFor, KeyPicker, Selected, Tab};
use noot_core::TICKS_PER_BEAT as BEAT;
use noot_ui::timeline::HEADS;

const BAR: i64 = 4 * BEAT;

/// The song editor of a project in A minor, with a bar each of Am F C E, twice over. E major
/// has a G#, which A minor has not. The empty song is drawn 16 bars wide.
fn in_a_minor() -> Display {
    let mut display = Display::new();
    display.run(Action::ShowTab(Tab::Song));
    display.run(Action::ShowKeyPicker(KeyFor::Song));
    let picker = display.app.key_picker.unwrap();
    display.run(Action::SetKeyPicker(KeyPicker { key: "A minor".parse().unwrap(), ..picker }));
    display.run(Action::ChooseKey);
    for (bar, name) in ["Am", "F", "C", "E", "Am", "F", "C", "E"].iter().enumerate() {
        display.run(Action::AddChord { start: bar as i64 * BAR, length: BAR, chord: name.parse().unwrap() });
    }
    display.run(Action::Select(Selected::Nothing));
    display
}

/// Where a bar of the song is across the screen. Bars are counted from 1 and may be part bars.
fn across(display: &Display, bar: f32) -> f32 {
    let view = &display.screen.timeline;
    HEADS + ((bar - 1.0) * 4.0 - view.first) * view.beat
}

/// The middle of the chord track, top to bottom: where its name is.
fn track(display: &Display) -> f32 {
    display.find("CHORDS").y
}

/// A place on the chords of the chord track, at a bar.
fn on_chords(display: &Display, bar: f32) -> Pos2 {
    pos2(across(display, bar), track(display) + 8.0)
}

/// A place on the strip of keys along the top of the chord track, at a bar.
fn on_keys(display: &Display, bar: f32) -> Pos2 {
    pos2(across(display, bar), track(display) - 14.0)
}

/// The chords of the song as (name, first bar, how many bars).
fn chords(display: &Display) -> Vec<(String, f32, f32)> {
    let bars = |ticks: i64| ticks as f32 / BAR as f32;
    display.app.doc().chords.iter().map(|c| (c.chord.to_string(), bars(c.start) + 1.0, bars(c.length))).collect()
}

fn names(display: &Display) -> String {
    display.app.doc().chords.iter().map(|c| c.chord.to_string()).collect::<Vec<_>>().join(" ")
}

/// The button of a home note in the key picker: the copy of its name just under the heading.
fn home_note(display: &Display, name: &str) -> Pos2 {
    let heading = display.find("HOME NOTE").y;
    let under = display.all(name).into_iter().find(|at| at.y > heading && at.y < heading + 32.0);
    under.unwrap_or_else(|| panic!("no home note {name}"))
}

/// The copy of this text that is lowest on the screen: the button of a dialog, not the one
/// behind it.
fn lowest(display: &Display, text: &str) -> Pos2 {
    display.all(text).into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap()
}

#[test]
fn the_chord_track_is_a_row_of_the_song_editor_and_a_song_starts_with_no_key() {
    let mut display = Display::new();
    display.run(Action::ShowTab(Tab::Song));
    assert!(display.shows("CHORDS") && display.shows("Set key"));
    assert!(display.find("TEMPO").y < track(&display), "under the tempo row");
    // The transport has a place for the key and the chord, with nothing in it yet.
    assert!(display.shows("KEY") && display.shows("CHORD NOW") && display.count("-") >= 2);
}

#[test]
fn each_chord_is_drawn_with_its_name_and_its_numeral_in_the_key() {
    let display = in_a_minor();
    assert!(display.shows("Key: A minor"), "the full name of the key, where the song starts");
    assert!(display.shows("Key: A min"), "the short name, at the head of the track");
    let on_track =
        |text: &str| display.all(text).into_iter().filter(|at| (at.y - track(&display)).abs() < 22.0).count();
    assert_eq!([on_track("Am"), on_track("F"), on_track("C"), on_track("E")], [2, 2, 2, 2]);
    assert_eq!([on_track("i"), on_track("VI"), on_track("III"), on_track("V")], [2, 2, 2, 2]);
    assert_eq!(on_track("!"), 2, "E major is outside A minor both times");
}

#[test]
fn a_double_click_on_the_chord_track_adds_a_chord_for_the_bar_and_its_name_is_typed_in_the_panel() {
    let mut display = in_a_minor();
    display.double_click(on_chords(&display, 10.4));
    assert_eq!(chords(&display).last().unwrap(), &("Am".to_string(), 10.0, 1.0), "the home chord, from the bar line");
    assert!(display.shows("CHORD") && display.shows("A minor triad") && display.shows("A C E"));
    assert!(display.shows("from bar 10.1, 1 bar") && display.shows("i in A minor"));

    // The name is in the field of the panel, on the right of the screen.
    let field = *display.all("Am").last().unwrap();
    display.click(field);
    display.press_with(CTRL, Key::A);
    display.type_text("D minor 7");
    display.press(Key::Enter);
    assert_eq!(chords(&display).last().unwrap().0, "Dm7");
    assert!(display.shows("D minor seventh") && display.shows("D F A C") && display.shows("iv7 in A minor"));
}

#[test]
fn what_is_typed_that_is_not_a_chord_changes_nothing_and_the_status_line_says_how_a_chord_is_typed() {
    let mut display = in_a_minor();
    display.click(on_chords(&display, 2.5));
    let field = *display.all("F").last().unwrap();
    display.click(field);
    display.press_with(CTRL, Key::A);
    display.type_text("F wobbly");
    display.press(Key::Enter);
    assert_eq!(names(&display), "Am F C E Am F C E");
    assert!(display.shows("\"F wobbly\" is not a chord. A chord is typed as E major, C minor 7, Cm7, F add6 or G/B"));
}

#[test]
fn a_click_on_a_chord_outside_the_key_says_why_it_is_outside() {
    let mut display = in_a_minor();
    display.click(on_chords(&display, 4.5));
    assert!(matches!(display.app.view.selected, Selected::Chord(_)));
    assert!(display.shows("E is outside A minor"));
    assert!(display.shows("G# is not a note of the key.") && display.shows("It is inside A harmonic minor."));

    display.click(on_chords(&display, 2.5));
    assert!(display.shows("VI in A minor") && !display.shows("F is outside A minor"));
}

#[test]
fn a_chord_is_dragged_along_the_track_and_its_end_is_dragged_to_make_it_longer() {
    let mut display = in_a_minor();
    display.drag(on_chords(&display, 8.5), on_chords(&display, 11.6));
    assert_eq!(
        chords(&display).last().unwrap(),
        &("E".to_string(), 11.0, 1.0),
        "taken by its middle, let go in bar 11"
    );
    assert_eq!(display.app.undo_label(), Some("Move chord"));

    let end = on_chords(&display, 12.0) - egui::vec2(2.0, 0.0);
    display.drag(end, on_chords(&display, 14.1));
    assert_eq!(chords(&display).last().unwrap(), &("E".to_string(), 11.0, 3.0));

    // It cannot be put on another chord.
    display.drag(on_chords(&display, 12.0), on_chords(&display, 2.0));
    assert_eq!(chords(&display).last().unwrap(), &("E".to_string(), 11.0, 3.0));
    assert!(display.shows("there is another chord in the way"));
}

#[test]
fn a_chord_is_deleted_with_the_button_of_its_panel() {
    let mut display = in_a_minor();
    display.click(on_chords(&display, 8.5));
    display.click_on("Delete chord");
    assert_eq!(names(&display), "Am F C E Am F C");
    assert!(display.shows("SONG"), "the panel is about the song again");
}

#[test]
fn the_key_of_the_song_is_chosen_in_the_key_picker() {
    let mut display = Display::new();
    display.run(Action::ShowTab(Tab::Song));
    display.click_on("Set key");
    assert!(display.shows("The key the song starts in") && display.shows("HOME NOTE") && display.shows("SCALE"));
    for family in
        ["THE MAJOR SCALE AND ITS MODES", "THE HARMONIC MINOR AND ITS MODES", "THE MELODIC MINOR AND ITS MODES"]
    {
        assert!(display.shows(family), "{family}");
    }
    assert!(display.shows("NOTES OF C MAJOR") && display.shows("C  D  E  F  G  A  B"), "it starts on C major");
    assert!(display.shows("C I    Dm ii    Em iii    F IV    G V    Am vi    Bdim vii°"));

    display.click(home_note(&display, "D"));
    display.click_on("Dorian");
    assert!(display.shows("NOTES OF D DORIAN") && display.shows("D  E  F  G  A  B  C"));
    assert!(display.shows("Shown on the transport as \"D dor\"."));
    assert_eq!(display.app.doc().key, None, "nothing is changed until the key is chosen");

    display.click(lowest(&display, "Set key"));
    assert_eq!(display.app.doc().key, Some("D Dorian".parse().unwrap()));
    assert!(display.shows("Key: D Dorian") && display.shows("Key: D dor") && display.shows("D dor"));
    assert!(!display.shows("HOME NOTE"), "the key picker has gone");
}

#[test]
fn the_other_names_of_a_scale_are_beside_it_and_the_search_finds_it_by_any_of_them() {
    let mut display = Display::new();
    display.run(Action::ShowTab(Tab::Song));
    display.click_on("Set key");
    assert!(display.shows("Aeolian, natural minor") && display.shows("Super Locrian bb7"));

    display.click_on("Search scales, by any name");
    display.type_text("aeolian dom");
    display.settle();
    assert!(display.shows("Mixolydian b6") && display.shows("Aeolian dominant"));
    assert!(!display.shows("Minor") && !display.shows("Dorian"), "the scales that do not match are out of the list");
}

#[test]
fn the_arrow_keys_go_through_the_home_notes_and_the_scales_and_m_says_whether_the_chords_go_too() {
    let mut display = in_a_minor();
    display.double_click(on_keys(&display, 5.1));
    display.press(Key::ArrowRight);
    display.press(Key::ArrowRight);
    assert!(display.shows("NOTES OF B MINOR"), "two notes up from A");
    display.press(Key::ArrowDown);
    assert!(display.shows("NOTES OF B LOCRIAN"), "the scale after Minor in the list");
    display.press(Key::ArrowUp);
    display.press(Key::M);
    display.press(Key::Enter);
    assert_eq!(display.app.doc().key_changes[0].key, "B minor".parse().unwrap());
    assert_eq!(names(&display), "Am F C E Am F C E", "M switched the chords off");
}

#[test]
fn escape_puts_the_key_picker_away_and_changes_nothing() {
    let mut display = in_a_minor();
    display.click_on("Key: A min");
    assert!(display.shows("Now: A minor") && display.shows("NOTES OF A MINOR"));
    display.click(home_note(&display, "B"));
    display.press(Key::Escape);
    assert!(!display.shows("HOME NOTE"));
    assert_eq!(display.app.doc().key, Some("A minor".parse().unwrap()));
}

#[test]
fn a_double_click_on_the_strip_of_keys_adds_a_change_of_key_that_takes_the_chords_after_it_with_it() {
    let mut display = in_a_minor();
    display.double_click(on_keys(&display, 5.1));
    assert!(display.shows("Key change at bar 5.1") && display.shows("Now: A minor"));
    assert!(display.shows("no chord would move"), "the key is still the one in force");

    display.click(home_note(&display, "B"));
    assert!(display.shows("NOTES OF B MINOR") && display.shows("B  C#  D  E  F#  G  A"));
    assert!(display.shows("bars 5.1 to 8.4: Am F C E to Bm G D F#"), "what the chords would become");

    display.click_on("Add key change");
    assert_eq!(names(&display), "Am F C E Bm G D F#");
    assert!(display.shows("Key change: B minor"));
    // The change is selected, and the panel is about it.
    assert!(display.shows("KEY CHANGE") && display.shows("At bar 5.1") && display.shows("from A minor"));
    assert!(display.shows("B C# D E F# G A"));
    assert!(display.shows("Key: A minor to B minor, 4 chords moved with it"));
}

#[test]
fn a_change_of_key_can_leave_the_chords_where_they_are() {
    let mut display = in_a_minor();
    display.double_click(on_keys(&display, 5.1));
    display.click(home_note(&display, "B"));
    display.click_on("Move the chords too");
    display.click_on("Add key change");
    assert_eq!(names(&display), "Am F C E Am F C E");
    assert_eq!(display.app.doc().key_changes.len(), 1);
    // Under B minor, A minor and F are chords with a note that the key has not.
    assert!(display.count("!") > 2);
}

#[test]
fn a_change_of_key_is_given_another_key_dragged_along_the_strip_and_deleted() {
    let mut display = in_a_minor();
    display.run(Action::ShowKeyPicker(KeyFor::New(4 * BAR)));
    display.click(home_note(&display, "B"));
    display.click_on("Add key change");

    display.click_on("Choose another key");
    display.click_on("Dorian");
    display.click_on("Change key");
    assert!(display.shows("Key change: B Dorian"));
    assert_eq!(names(&display), "Am F C E Bm G D F#", "a change of scale moves no chord");

    let chip = display.find("Key change: B Dorian");
    display.drag(chip, on_keys(&display, 7.1));
    assert_eq!(display.app.doc().key_changes[0].tick, 6 * BAR, "to the bar line of bar 7");

    display.click_on("Delete this change of key");
    assert!(display.app.doc().key_changes.is_empty() && !display.shows("Key change: B Dorian"));
}

#[test]
fn the_transport_has_the_key_and_the_chord_at_the_cursor() {
    let mut display = in_a_minor();
    display.run(Action::ShowKeyPicker(KeyFor::New(4 * BAR)));
    display.click(home_note(&display, "B"));
    display.click_on("Add key change");
    // The transport is the bar under the tabs.
    let in_transport = |display: &Display, text: &str| display.all(text).into_iter().any(|at| at.y < 92.0);

    display.run(Action::SetSongCursor(BAR));
    assert!(in_transport(&display, "A min") && in_transport(&display, "F"));
    display.run(Action::SetSongCursor(7 * BAR));
    assert!(in_transport(&display, "B min") && in_transport(&display, "F#"));
}

#[test]
fn the_panel_of_the_song_adds_a_chord_and_a_change_of_key_at_the_cursor() {
    let mut display = in_a_minor();
    display.run(Action::SetSongCursor(9 * BAR));
    display.click_on("Add a chord");
    assert_eq!(chords(&display).last().unwrap(), &("Am".to_string(), 10.0, 1.0));

    display.run(Action::Select(Selected::Nothing));
    display.click_on("Add a change of key");
    assert!(display.shows("Key change at bar 10.1"));
}
