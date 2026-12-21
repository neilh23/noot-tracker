//! Which module the note keys play, and where they are silent.

mod common;

use common::{Studio, peak};
use noot_app::{Action, Cursor, Selected, Tab};
use noot_doc::Id;

/// A sine wired to the output, called Lead. It is selected.
fn with_a_lead() -> (Studio, Id) {
    let mut studio = Studio::new();
    let lead = studio.add_wired("noot.sine");
    studio.run(Action::RenameModule { id: lead, name: "Lead".into() });
    (studio, lead)
}

/// Under this, what is heard is the last of a note that was let go a second ago.
const SILENT: f32 = 0.001;

/// How loud the Z key is, held for a moment.
fn z_key(studio: &mut Studio) -> f32 {
    studio.settle();
    studio.live.key(0, true);
    let heard = peak(&studio.sound(4800));
    studio.live.key(0, false);
    studio.sound(48_000);
    heard
}

fn played(studio: &Studio) -> Option<&str> {
    studio.app.played().map(|module| module.name.as_str())
}

#[test]
fn the_note_keys_go_on_playing_the_last_module_that_takes_notes() {
    let (mut studio, lead) = with_a_lead();
    assert_eq!(played(&studio), Some("Lead"));

    // An effect is added and selected: it takes no notes, so the keys still play Lead.
    let filter = studio.add("noot.filter");
    assert_eq!(studio.app.view.selected, Selected::Module(filter));
    assert_eq!(played(&studio), Some("Lead"));
    assert!(z_key(&mut studio) > 0.05);

    // The same with a modulator, a link or nothing selected.
    studio.add("noot.lfo");
    assert_eq!(played(&studio), Some("Lead"));
    let link = studio.app.doc().links[0].id;
    for selected in [Selected::Link(link), Selected::Nothing] {
        studio.run(Action::Select(selected));
        assert!(z_key(&mut studio) > 0.05, "with {selected:?} selected");
    }

    // Another module that takes notes is selected, and the keys play that one. It is wired
    // to nothing.
    studio.add("noot.synth");
    assert_eq!(played(&studio), Some("Simple synth"));
    assert!(z_key(&mut studio) < SILENT);
    studio.run(Action::Select(Selected::Module(lead)));
    assert!(z_key(&mut studio) > 0.05);
}

#[test]
fn a_module_that_has_been_deleted_is_played_no_more() {
    let (mut studio, _) = with_a_lead();
    studio.run(Action::DeleteSelected);
    assert_eq!(played(&studio), None);
    assert!(z_key(&mut studio) < SILENT);

    studio.run(Action::Undo);
    studio.run(Action::Select(Selected::Nothing));
    assert_eq!(played(&studio), None, "until it is selected again");
}

#[test]
fn in_the_pattern_editor_the_note_keys_play_the_module_of_the_pattern() {
    let (mut studio, lead) = with_a_lead();
    studio.run(Action::AddPattern(lead));
    // A synth that is wired to nothing is the one that was selected last.
    studio.add("noot.synth");
    studio.run(Action::Select(Selected::Nothing));
    assert_eq!(played(&studio), Some("Simple synth"));

    studio.run(Action::ShowTab(Tab::Pattern));
    assert_eq!(played(&studio), Some("Lead"));
    assert!(z_key(&mut studio) > 0.05);
    studio.run(Action::ShowTab(Tab::Modules));
    assert_eq!(played(&studio), Some("Simple synth"));
}

#[test]
fn the_note_keys_are_silent_where_letters_and_numbers_are_typed_into_a_pattern() {
    let (mut studio, lead) = with_a_lead();
    studio.run(Action::AddPattern(lead));
    studio.run(Action::ShowTab(Tab::Pattern));
    let on = |studio: &mut Studio, part: usize| {
        studio.run(Action::SetCursor { cursor: Cursor { row: 0, track: 0, part }, select: false });
    };
    on(&mut studio, 0);
    assert!(z_key(&mut studio) > 0.05, "on a note");

    // The volume and the effect of a cell: C and E are numbers there, and S is an effect.
    for part in [1, 3, 4] {
        on(&mut studio, part);
        assert!(z_key(&mut studio) < SILENT, "on part {part} of the cell");
    }

    // A MIDI keyboard types nothing, so it still plays.
    studio.live.midi(60, 100, true, 0);
    assert!(peak(&studio.sound(4800)) > 0.05);
    studio.live.midi(60, 0, false, 0);
    studio.sound(48_000);

    // And in a parameter column, which is typed into from its first place on.
    studio.run(Action::AddParamColumn { module: lead, param: 0 });
    let tracks = studio.app.pattern().unwrap().tracks.len();
    studio.run(Action::SetCursor { cursor: Cursor { row: 0, track: tracks, part: 1 }, select: false });
    assert!(z_key(&mut studio) < SILENT);

    // Away from the pattern editor the keys play again, wherever its cursor was left.
    studio.run(Action::ShowTab(Tab::Modules));
    assert!(z_key(&mut studio) > 0.05);
}
