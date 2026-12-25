//! What the first week of testing asked of the keys and the editors: what the note keys
//! play, a double click on a module, the pattern editor's Delete and paste, the list of
//! effects, and modules listed in groups.

mod common;

use common::{CTRL, Display};
use egui::{Event, Key, Modifiers, PointerButton, pos2};
use noot_app::{Action, Cursor, Selected, Tab};
use noot_core::TICKS_PER_BEAT;
use noot_doc::{Effect, Id, Note};

/// The frames in a beat, at the tempo a new project has.
const BEAT: usize = 24_000;

/// A synth called Lead and a filter called Tone on the floor. Tone was added last, so it
/// is the one selected.
fn lead_and_tone() -> (Display, Id, Id) {
    let mut display = Display::new();
    let lead = display.add("noot.synth", [200.0, 200.0]);
    display.run(Action::RenameModule { id: lead, name: "Lead".into() });
    let tone = display.add("noot.filter", [200.0, 400.0]);
    display.run(Action::RenameModule { id: tone, name: "Tone".into() });
    (display, lead, tone)
}

/// Lead with a pattern in the pattern editor: C-4 on the first row and D-4 on the second.
fn with_a_pattern() -> Display {
    let (mut display, lead, _) = lead_and_tone();
    display.run(Action::AddPattern(lead));
    display.run(Action::ShowTab(Tab::Pattern));
    display.press(Key::Z);
    display.press(Key::X);
    display.run(Action::SetCursor { cursor: Cursor::default(), select: false });
    display
}

fn note(display: &Display, row: u32) -> Note {
    display.app.pattern().unwrap().tracks[0].cells.get(&row).map_or(Note::None, |cell| cell.note)
}

/// A double click with Shift held.
fn shift_double_click(display: &mut Display, at: egui::Pos2) {
    let modifiers = Modifiers::SHIFT;
    display.frame(vec![Event::PointerMoved(at)], modifiers);
    for pressed in [true, false, true, false] {
        let button = Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers };
        display.frame(vec![button], modifiers);
    }
    display.settle();
}

#[test]
fn the_transport_says_which_module_the_note_keys_play_and_in_which_octave() {
    let (mut display, _, tone) = lead_and_tone();
    assert_eq!(display.app.view.selected, Selected::Module(tone));
    assert!(display.shows("KEYS PLAY") && display.shows("Lead, octave 4"), "a filter takes no notes");

    display.press(Key::CloseBracket);
    assert!(display.shows("Lead, octave 5"));
    display.press(Key::OpenBracket);
    display.run(Action::Select(Selected::Nothing));
    assert!(display.shows("Lead, octave 4"));
}

#[test]
fn a_double_click_on_a_module_shows_every_setting_it_has() {
    let (mut display, lead, _) = lead_and_tone();
    display.click_on("Full view");
    display.run(Action::Select(Selected::Nothing));
    assert!(!display.shows("SETTINGS"));

    display.double_click(display.find("Lead"));
    assert_eq!(display.app.view.selected, Selected::Module(lead));
    assert!(display.app.view.full_view && display.shows("SETTINGS"));
    assert_eq!(display.app.view.tab, Tab::Modules);
}

#[test]
fn shift_and_a_double_click_on_a_module_opens_its_pattern_and_so_does_enter() {
    let (mut display, lead, tone) = lead_and_tone();
    display.run(Action::AddPattern(lead));
    display.run(Action::Select(Selected::Module(tone)));

    let on_its_box = display.all("Lead")[0];
    shift_double_click(&mut display, on_its_box);
    assert_eq!(display.app.view.tab, Tab::Pattern);
    assert_eq!(display.app.pattern().unwrap().module, lead);
    assert!(display.app.view.also.is_empty(), "it was not picked for a group on the way");

    display.run(Action::ShowTab(Tab::Modules));
    display.press(Key::Enter);
    assert_eq!(display.app.view.tab, Tab::Pattern);
}

#[test]
fn delete_takes_a_row_out_and_a_full_stop_empties_a_cell() {
    let mut display = with_a_pattern();
    display.press(Key::Delete);
    assert_eq!((note(&display, 0), note(&display, 1)), (Note::On(62), Note::None), "the D has moved up");

    display.press(Key::Period);
    assert_eq!(note(&display, 0), Note::None);
    assert!(!display.shows("D-4"));
}

#[test]
fn copy_and_paste_arrive_as_plain_keys_when_no_text_is_being_typed() {
    // The window hands Ctrl+C and Ctrl+V over as keys while no text field has the keyboard.
    let mut display = with_a_pattern();
    display.press_with(CTRL, Key::C);
    display.run(Action::SetCursor { cursor: Cursor { row: 8, track: 0, part: 0 }, select: false });
    display.press_with(CTRL, Key::V);
    assert_eq!(note(&display, 8), Note::On(60));
    assert_eq!(display.app.undo_label(), Some("Paste cells"));
}

#[test]
fn the_heading_of_a_track_says_when_its_module_is_muted_or_soloed() {
    let mut display = with_a_pattern();
    assert!(!display.shows("MUTED") && !display.shows("SOLO"));
    display.press_with(Modifiers::ALT, Key::M);
    assert!(display.shows("MUTED"));
    display.press_with(Modifiers::ALT, Key::M);
    display.press_with(Modifiers::ALT, Key::S);
    assert!(display.shows("SOLO") && !display.shows("MUTED"));
}

#[test]
fn an_effect_that_means_nothing_to_the_module_of_the_pattern_is_drawn_struck_through() {
    let mut display = with_a_pattern();
    let lead = display.app.pattern().unwrap().id;
    let on = |display: &mut Display, row: u32, select: bool| {
        display.run(Action::SetCursor { cursor: Cursor { row, track: 0, part: 3 }, select })
    };
    // Reverse is an effect of the beat slicer. It is copied from a pattern of one.
    let slicer = display.add("noot.slicer", [400.0, 200.0]);
    display.run(Action::AddPattern(slicer));
    on(&mut display, 0, false);
    display.run(Action::Type('R'));
    on(&mut display, 0, false);
    on(&mut display, 0, true);
    display.run(Action::Copy);
    display.run(Action::SelectPattern(lead));
    on(&mut display, 1, false);
    display.run(Action::Paste);
    // A cut is for every module.
    on(&mut display, 0, false);
    display.run(Action::Type('C'));
    on(&mut display, 8, false);
    let struck = |display: &Display, effect: &str| {
        let at = display.find(effect);
        let through = |(y, left, right): &(f32, f32, f32)| (y - at.y).abs() < 4.0 && *left < at.x && at.x < *right;
        display.levels.iter().any(|line| through(line) && line.2 - line.1 < 60.0)
    };
    assert!(struck(&display, "R00"), "Lead is a synth: it does nothing with a reverse");
    assert!(!struck(&display, "C00"));
}

#[test]
fn a_right_click_on_an_effect_lists_the_effects_and_a_click_on_one_writes_it() {
    let mut display = with_a_pattern();
    let (effect, row_2) = (display.all("FX")[0].x, display.find("02").y);
    display.right_click(pos2(effect, row_2));
    assert_eq!(display.app.view.cursor.row, 2);
    assert!(display.shows("WITH EVERY MODULE") && display.shows("S   Retrigger") && display.shows("X   Set panning"));
    assert!(display.shows("Cuts the note off this many 256ths of a row after its row starts"));
    assert!(!display.shows("WITH LEAD"), "a synth adds no effects of its own");

    display.click_on("S   Retrigger");
    let cell = display.app.pattern().unwrap().tracks[0].cells[&2];
    assert_eq!(cell.effect, Some(Effect { command: 'S', value: 0 }));
    assert!(!display.shows("WITH EVERY MODULE"), "the list has gone");
    assert_eq!(display.app.view.cursor, Cursor { row: 2, track: 0, part: 4 }, "on the number");
}

#[test]
fn the_list_of_effects_has_those_of_the_module_and_escape_puts_it_away() {
    let mut display = Display::new();
    let slicer = display.add("noot.slicer", [200.0, 200.0]);
    display.run(Action::RenameModule { id: slicer, name: "Break".into() });
    display.run(Action::AddPattern(slicer));
    display.run(Action::ShowTab(Tab::Pattern));
    display.run(Action::SetCursor { cursor: Cursor { row: 0, track: 0, part: 3 }, select: false });
    display.press_with(Modifiers::ALT, Key::E);
    assert!(display.shows("WITH BREAK") && display.shows("R   Reverse") && display.shows("O   Offset"));

    display.press(Key::Escape);
    assert!(!display.shows("WITH BREAK"));
    assert_eq!(display.app.view.tab, Tab::Pattern);

    // A right click on a note opens no list.
    let (note, row_2) = (display.all("NOTE")[0].x, display.find("02").y);
    display.right_click(pos2(note, row_2));
    assert!(!display.shows("WITH EVERY MODULE"));
}

#[test]
fn the_list_for_adding_a_module_is_in_groups_by_what_the_modules_do() {
    let mut display = Display::new();
    display.click_on("+ Add module");
    // The inputs are on one page, in four groups with a column each. The SoundFont player is
    // with the modules that load samples.
    display.click_on("Inputs");
    let across = ["SYNTHS", "SAMPLE-BASED", "OTHER INPUT", "VOICE MANIPULATION"].map(|text| display.find(text));
    assert!(across.is_sorted_by(|a, b| a.x + 100.0 < b.x && a.y == b.y), "{across:?}");
    let (synths, piano) = (display.find("SYNTHS"), display.find("Piano"));
    assert!(piano.x - synths.x < 60.0 && synths.y < piano.y);
    let loaded = ["SAMPLE-BASED", "Sample player", "SF2 player"].map(|text| display.find(text));
    assert!(loaded.is_sorted_by(|a, b| a.y < b.y && (a.x - b.x).abs() < 60.0), "{loaded:?}");
    assert!(!display.shows("DYNAMICS") && !display.shows("MODULATORS"));

    // The effects are on the next page, with the modules that sound leaves by.
    display.click_on("Effects");
    let headings = ["DYNAMICS", "EQ AND FILTER", "DELAY AND REVERB", "DRIVE", "MODULATION EFFECTS", "LIVE EFFECTS"];
    for heading in headings.into_iter().chain(["NOTE EFFECTS", "UTILITY", "OUTPUTS"]) {
        assert!(display.shows(heading), "no heading {heading}");
    }
    assert!(display.shows("Compressor") && !display.shows("SYNTHS") && !display.shows("MODULATORS"));
    assert!(display.shows("NOTE EFFECTS") && display.shows("Arpeggiator"));

    display.click_on("Modulators");
    assert!(display.shows("MODULATORS") && display.shows("LFO") && !display.shows("DYNAMICS"));
    // The modules for voices have a part of the page of inputs to themselves.
    display.click_on("Inputs");
    let voices = ["VOICE MANIPULATION", "AutoNoot", "UtaNoot", "VocalNoot"].map(|text| display.find(text));
    assert!(voices.is_sorted_by(|a, b| a.y < b.y && (a.x - b.x).abs() < 60.0), "{voices:?}");
    // Under its heading, and above the next one.
    display.click_on("Effects");
    let (dynamics, limiter, next) = (display.find("DYNAMICS"), display.find("Limiter"), display.find("EQ AND FILTER"));
    assert!(limiter.x - dynamics.x < 60.0 && dynamics.y < limiter.y && limiter.y < next.y);

    display.click_on("Chorus");
    assert_eq!(display.app.doc().modules.last().unwrap().kind, "noot.chorus");
}

#[test]
fn the_browser_lists_the_modules_under_a_heading_for_each_group() {
    let mut display = Display::new();
    display.click_on("Browser");
    (0..10).for_each(|_| {
        display.app.wait();
        display.settle();
    });
    display.click(display.all("Modules")[1]);
    assert!(display.find("SYNTHS").y < display.find("Acid synth").y);
    // The list is longer than the screen. Further down, the next groups have their modules under them.
    display.scroll(display.find("Acid synth"), 150.0);
    assert!(display.find("SAMPLE-BASED").y < display.find("Beat slicer").y);
    display.scroll(display.find("SAMPLE-BASED"), 300.0);
    assert!(display.find("OTHER INPUT").y < display.find("Looper").y);
    assert!(display.find("VOICE MANIPULATION").y < display.find("AutoNoot").y);
}

// ---- The record button

/// Where the record button is: the third button of the transport, after play and stop, level
/// with the read-out.
fn record_button(display: &Display) -> egui::Pos2 {
    pos2(110.0, display.find("SIG").y + 8.0)
}

#[test]
fn the_record_button_beside_play_and_stop_records_what_is_played_into_the_pattern() {
    let mut display = with_a_pattern();
    display.run(Action::SetCursor { cursor: Cursor { row: 8, track: 0, part: 0 }, select: false });
    display.click(record_button(&display));
    assert!(display.app.recording_notes() && display.app.playing());

    // A note key is not typed at the cursor now: what is played goes where the music is.
    display.press(Key::C);
    assert_eq!(note(&display, 8), Note::None);

    display.press(Key::F10);
    assert!(!display.app.recording_notes() && display.app.playing(), "the pattern plays on");
    assert_eq!(display.app.status, "Recording is over");
}

/// Where the song is, in beats from its start.
fn beats(display: &Display) -> f64 {
    (display.app.position() as f64 / TICKS_PER_BEAT as f64 * 100.0).round() / 100.0
}

#[test]
fn in_song_mode_the_record_button_starts_the_song_at_the_cursor_and_with_shift_at_its_start() {
    let mut display = with_a_pattern();
    display.run(Action::SetSongMode(true));
    display.run(Action::SetSongCursor(8 * TICKS_PER_BEAT));
    display.click(record_button(&display));
    display.play_on(BEAT);
    assert!(display.app.recording() && !display.app.recording_notes());
    assert_eq!(beats(&display), 9.0, "a beat on from the cursor");

    display.click(record_button(&display));
    assert!(!display.app.view.record && display.app.playing(), "record is off, and the song plays on");

    display.click_with(Modifiers::SHIFT, record_button(&display));
    display.play_on(BEAT);
    assert!(display.app.recording());
    assert_eq!(beats(&display), 1.0, "a beat on from the start of the song");

    // The key for it is Shift and F10.
    display.press(Key::F10);
    display.press_with(Modifiers::SHIFT, Key::F10);
    display.play_on(BEAT);
    assert!(display.app.recording());
    assert_eq!(beats(&display), 1.0);
}

#[test]
fn how_notes_are_recorded_is_set_on_the_settings_tab() {
    let mut display = Display::new();
    display.run(Action::ShowTab(Tab::Settings));
    display.turn_to("RECORDING NOTES");
    let how = |display: &Display| display.app.settings().recording;
    assert!(how(&display).count_in && how(&display).snap_ms == 20 && !how(&display).to_rows && !how(&display).replace);

    display.click_on("Replaces it");
    display.click_on("Snapped to the rows");
    display.click_on("50 ms");
    display.click(display.beside("Count-in", "Off"));
    let set = how(&display);
    assert_eq!((set.count_in, set.snap_ms, set.to_rows, set.replace), (false, 50, true, true));
}
