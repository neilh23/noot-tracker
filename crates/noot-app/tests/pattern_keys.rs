//! Keys of the pattern editor that came out of testing: Delete and the full stop, the list of
//! effects, mute and solo for the module of the track, and Enter on a module.

mod common;

use common::*;
use noot_app::{Action, Cursor, Selected, Tab, effects_of_the_program};
use noot_doc::{Effect, Id, Note};

/// A sine wired to the output with a pattern in the editor: C, D, E and F on the first four
/// rows of track 0, and a G on row 1 of track 1. The cursor is back on the first row.
fn with_notes() -> (Studio, Id) {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::AddPattern(sine));
    studio.run(Action::ShowTab(Tab::Pattern));
    [0, 2, 4, 5].into_iter().for_each(|key| studio.run(Action::EnterNote(key)));
    on(&mut studio, 1, 1, 0);
    studio.run(Action::EnterNote(7));
    on(&mut studio, 0, 0, 0);
    (studio, sine)
}

fn on(studio: &mut Studio, row: u32, track: usize, part: usize) {
    studio.run(Action::SetCursor { cursor: Cursor { row, track, part }, select: false });
}

/// The notes of the first rows of a track.
fn notes(studio: &Studio, track: usize) -> Vec<Note> {
    (0..5).map(|row| studio.cell(track, row).note).collect()
}

const NONE: Note = Note::None;

#[test]
fn delete_takes_the_row_at_the_cursor_out_of_its_track_as_insert_puts_one_in() {
    let (mut studio, _) = with_notes();
    on(&mut studio, 1, 0, 0);
    studio.keys(&["Delete"]);
    assert_eq!(notes(&studio, 0), [Note::On(60), Note::On(64), Note::On(65), NONE, NONE], "the D has gone");
    assert_eq!(notes(&studio, 1)[1], Note::On(67), "the other track is as it was");
    assert_eq!(studio.app.undo_label(), Some("Take a row out"));

    studio.keys(&["Insert"]);
    assert_eq!(notes(&studio, 0), [Note::On(60), NONE, Note::On(64), Note::On(65), NONE]);
    // Backspace takes a row out as well, as it always did.
    studio.keys(&["Backspace"]);
    assert_eq!(notes(&studio, 0), [Note::On(60), Note::On(64), Note::On(65), NONE, NONE]);
}

#[test]
fn a_full_stop_empties_the_cell_at_the_cursor_and_moves_nothing() {
    let (mut studio, _) = with_notes();
    on(&mut studio, 1, 0, 0);
    studio.keys(&["."]);
    assert_eq!(notes(&studio, 0), [Note::On(60), NONE, Note::On(64), Note::On(65), NONE]);
    assert_eq!(studio.app.view.cursor.row, 2, "down by the edit step, like a note");
}

#[test]
fn with_cells_selected_delete_and_the_full_stop_both_empty_them() {
    for key in ["Delete", "."] {
        let (mut studio, _) = with_notes();
        on(&mut studio, 1, 0, 0);
        studio.run(Action::SetCursor { cursor: Cursor { row: 2, track: 1, part: 0 }, select: true });
        studio.keys(&[key]);
        assert_eq!(notes(&studio, 0), [Note::On(60), NONE, NONE, Note::On(65), NONE], "with {key}");
        assert_eq!(notes(&studio, 1), [NONE; 5], "with {key}");
    }
}

#[test]
fn the_effects_that_can_be_typed_are_those_of_every_module_and_those_its_module_adds() {
    let (mut studio, _) = with_notes();
    let letters = |studio: &Studio| studio.app.effects().iter().map(|(letter, ..)| *letter).collect::<String>();
    assert_eq!(studio.app.effects(), effects_of_the_program().collect::<Vec<_>>(), "a sine adds none");
    assert_eq!(letters(&studio), "QCSX");

    let slicer = studio.add("noot.slicer");
    studio.run(Action::AddPattern(slicer));
    assert_eq!(letters(&studio), "QCSXERO");
    let (_, name, about) = studio.app.effects()[5];
    assert_eq!((name, about), ("Reverse", "Plays the slice backwards. The number is not used"));

    // A module that is played through a note link is sent the effects as well.
    let sine = studio.add("noot.sine");
    studio.run(Action::AddPattern(sine));
    assert_eq!(letters(&studio), "QCSX");
    studio.run(Action::AddNoteLink { from: sine, to: slicer });
    assert_eq!(letters(&studio), "QCSXERO");
}

#[test]
fn a_delay_typed_on_the_row_of_a_note_off_lets_the_note_sound_that_much_longer() {
    // A note on the first row and a note off on the second. What is heard of the second row.
    let second_row = |delay: &str| {
        let mut studio = Studio::new();
        let sine = studio.add_wired("noot.sine");
        // It dies away at once when it is let go.
        let params = studio.app.descriptor("noot.sine").unwrap().params.as_slice();
        let release = params.iter().position(|param| param.name.as_str() == "release").unwrap();
        studio.run(Action::SetParam { module: sine, param: release, value: 1.0, done: true });
        studio.run(Action::AddPattern(sine));
        studio.run(Action::ShowTab(Tab::Pattern));
        studio.run(Action::EnterNote(0));
        on(&mut studio, 1, 0, 0);
        studio.run(Action::NoteOff);
        on(&mut studio, 1, 0, 3);
        delay.chars().for_each(|key| studio.run(Action::Type(key)));
        studio.settle();
        studio.run(Action::Play);
        studio.sound(2 * ROW)[ROW..].to_vec()
    };
    let (on_the_row, half_a_row_late) = (second_row(""), second_row("Q80"));
    // A row is 6000 frames.
    let before_half_way = 2000..3000;
    assert!(peak(&on_the_row[before_half_way.clone()]) < 0.01, "let go at the start of the row, it has died away");
    assert!(peak(&half_a_row_late[before_half_way]) > 0.2, "let go half a row later, it still sounds");
    assert!(peak(&half_a_row_late[3500..]) < 0.01, "and then it dies away");
}

#[test]
fn a_letter_that_is_no_effect_of_the_module_is_not_taken_and_the_status_line_says_so() {
    let (mut studio, sine) = with_notes();
    on(&mut studio, 0, 0, 3);
    // Where a sound starts is for a module that plays samples: a sine has no such effect.
    studio.run(Action::Type('O'));
    assert_eq!(studio.cell(0, 0).effect, None);
    let name = studio.app.name_of(sine);
    assert_eq!(studio.app.status, format!("{name} has no effect O: the list of effects shows the ones it has"));
    assert_eq!(studio.app.view.cursor.part, 3, "the cursor waits for a letter that is one");
    // Set panning is done by the program, for every module.
    studio.run(Action::Type('X'));
    assert_eq!(studio.cell(0, 0).effect, Some(Effect { command: 'X', value: 0 }));
}

#[test]
fn an_effect_chosen_from_the_list_is_written_and_the_cursor_is_left_on_its_number() {
    let (mut studio, _) = with_notes();
    // The list opens on an effect column and nowhere else.
    studio.run(Action::ShowEffects(true));
    assert!(!studio.app.view.effects, "the cursor is on a note");
    on(&mut studio, 0, 0, 5);
    studio.keys(&["Alt+E"]);
    assert!(studio.app.view.effects);

    studio.run(Action::SetEffect('S'));
    assert_eq!(studio.cell(0, 0).effect, Some(Effect { command: 'S', value: 0 }));
    assert_eq!(studio.app.view.cursor, Cursor { row: 0, track: 0, part: 4 });
    assert!(!studio.app.view.effects, "the list has gone");
    studio.run(Action::Type('0'));
    studio.run(Action::Type('4'));
    assert_eq!(studio.cell(0, 0).effect, Some(Effect { command: 'S', value: 4 }));
}

#[test]
fn the_list_of_effects_goes_when_the_cursor_leaves_the_effect_column() {
    let (mut studio, _) = with_notes();
    on(&mut studio, 0, 0, 3);
    studio.run(Action::ShowEffects(true));
    on(&mut studio, 1, 0, 3);
    assert!(studio.app.view.effects, "another row of the column");
    on(&mut studio, 1, 0, 0);
    assert!(!studio.app.view.effects);

    on(&mut studio, 0, 0, 3);
    studio.run(Action::ShowEffects(true));
    studio.run(Action::ShowTab(Tab::Modules));
    assert!(!studio.app.view.effects);
}

#[test]
fn the_mute_solo_and_bypass_keys_work_on_the_module_of_the_track_at_the_cursor() {
    let (mut studio, sine) = with_notes();
    // Something else is selected on the floor: it is the pattern's module that counts here.
    studio.run(Action::Select(Selected::Module(studio.main_out())));
    let flags = |studio: &Studio| {
        let module = studio.app.doc().module(sine).unwrap();
        (module.mute, module.solo, module.bypass)
    };
    studio.keys(&["Alt+S"]);
    assert_eq!(flags(&studio), (false, true, false));
    assert_eq!(studio.app.undo_label(), Some("Solo Sine"));
    studio.keys(&["Alt+S", "Alt+M"]);
    assert_eq!(flags(&studio), (true, false, false));
    studio.keys(&["Alt+M", "Alt+B"]);
    assert_eq!(flags(&studio), (false, false, true));
}

#[test]
fn solo_leaves_on_what_the_sound_of_the_module_goes_through() {
    // Sine into a filter into the output, and a second sine straight into the output.
    let mut studio = Studio::new();
    let (sine, filter) = (studio.add("noot.sine"), studio.add("noot.filter"));
    studio.run(Action::AddLink { from: sine, to: filter });
    studio.run(Action::AddLink { from: filter, to: studio.main_out() });
    let other = studio.add_wired("noot.sine");
    studio.run(Action::AddPattern(sine));
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.keys(&["Alt+S"]);

    studio.settle();
    studio.live.key(0, true);
    assert!(peak(&studio.sound(4800)) > 0.05, "the soloed sine is heard through its filter");
    studio.live.key(0, false);
    studio.sound(RATE);

    // The other sine is played by a pattern of its own, and is not heard.
    studio.run(Action::AddPattern(other));
    studio.run(Action::EnterNote(0));
    studio.run(Action::Play);
    assert!(peak(&studio.sound(BEAT)) < 0.001);
}

#[test]
fn enter_on_a_module_opens_its_pattern_and_gives_it_one_if_it_has_none() {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.keys(&["Enter"]);
    let made = studio.app.pattern().unwrap().clone();
    assert_eq!((studio.app.view.tab, made.module, made.name.as_str()), (Tab::Pattern, sine, "Pattern 1"));
    assert_eq!(studio.app.undo_label(), Some("New pattern for Sine"));

    // With a pattern of another module in the editor, it is the one the module plays that is opened.
    let synth = studio.add("noot.synth");
    studio.run(Action::AddPattern(synth));
    studio.run(Action::ShowTab(Tab::Modules));
    studio.run(Action::OpenPattern(sine));
    assert_eq!((studio.app.view.tab, studio.app.pattern().unwrap().id), (Tab::Pattern, made.id));
    assert_eq!(studio.app.doc().patterns.len(), 2, "none was added this time");
}

#[test]
fn a_module_is_selected_with_every_setting_in_view() {
    let mut studio = Studio::new();
    let sine = studio.add("noot.sine");
    studio.run(Action::ToggleFullView);
    studio.run(Action::Select(Selected::Nothing));
    assert!(!studio.app.view.full_view);

    studio.run(Action::OpenFullView(sine));
    assert_eq!((studio.app.view.selected, studio.app.view.full_view), (Selected::Module(sine), true));
}
