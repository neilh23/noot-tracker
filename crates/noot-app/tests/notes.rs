//! Note links: a module is played every note that another module is played.

mod common;

use common::{RATE, Studio, peak};
use noot_app::{Action, Selected};
use noot_doc::{Id, LinkKind};

/// Two sines. Keys is wired to nothing, so it is never heard, and it is the one the note
/// keys play. Pad is wired to the output. Returns (studio, Keys, Pad).
fn keys_and_a_pad() -> (Studio, Id, Id) {
    let mut studio = Studio::new();
    let pad = studio.add_wired("noot.sine");
    let keys = studio.add("noot.sine");
    studio.run(Action::RenameModule { id: pad, name: "Pad".into() });
    studio.run(Action::RenameModule { id: keys, name: "Keys".into() });
    (studio, keys, pad)
}

fn note_links(studio: &Studio) -> Vec<(Id, Id)> {
    let links = studio.app.doc().links.iter().filter(|link| link.kind == LinkKind::Note);
    links.map(|link| (link.from, link.to)).collect()
}

#[test]
fn a_note_link_has_a_module_played_the_notes_that_another_is_played() {
    let (mut studio, keys, pad) = keys_and_a_pad();
    studio.settle();
    studio.live.key(0, true);
    assert_eq!(peak(&studio.sound(4800)), 0.0, "Keys is wired to nothing");
    studio.live.key(0, false);

    studio.run(Action::AddNoteLink { from: keys, to: pad });
    assert_eq!(note_links(&studio), [(keys, pad)]);
    assert_eq!(studio.app.status, "Play Pad with the notes of Keys");
    assert_eq!(studio.app.view.selected, Selected::Link(studio.app.doc().links.last().unwrap().id));

    studio.run(Action::Select(Selected::Module(keys)));
    studio.settle();
    studio.live.key(0, true);
    assert!(peak(&studio.sound(4800)) > 0.05, "Pad plays the note of the Z key");
    studio.live.key(0, false);
    studio.sound(RATE * 2);
    assert_eq!(peak(&studio.sound(4800)), 0.0);
}

#[test]
fn a_note_link_is_undone_like_any_other_link() {
    let (mut studio, keys, pad) = keys_and_a_pad();
    studio.run(Action::AddNoteLink { from: keys, to: pad });
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(note_links(&studio), []);
    studio.keys(&["Ctrl+Shift+Z"]);
    assert_eq!(note_links(&studio), [(keys, pad)]);
}

#[test]
fn a_note_link_that_is_muted_passes_no_notes_on() {
    let (mut studio, keys, pad) = keys_and_a_pad();
    studio.run(Action::AddNoteLink { from: keys, to: pad });
    let link = studio.app.doc().links.last().unwrap().id;
    studio.run(Action::MuteLink { id: link, muted: true });
    studio.run(Action::Select(Selected::Module(keys)));
    studio.settle();
    studio.live.key(0, true);
    assert_eq!(peak(&studio.sound(4800)), 0.0);
}

#[test]
fn note_links_that_cannot_be_are_refused_with_the_reason() {
    let (mut studio, keys, pad) = keys_and_a_pad();
    studio.run(Action::AddNoteLink { from: keys, to: keys });
    assert_eq!(studio.app.status, "A module cannot be linked to itself");
    studio.run(Action::AddNoteLink { from: keys, to: studio.main_out() });
    assert_eq!(studio.app.status, "Main out plays no notes");

    studio.run(Action::AddNoteLink { from: keys, to: pad });
    studio.run(Action::AddNoteLink { from: keys, to: pad });
    assert_eq!(studio.app.status, "these two are already linked");
    // Notes that went round in a ring would never stop.
    studio.run(Action::AddNoteLink { from: pad, to: keys });
    assert!(studio.app.status.starts_with("the links make a loop through"), "{}", studio.app.status);
    assert_eq!(note_links(&studio), [(keys, pad)]);
}

#[test]
fn a_note_link_is_saved_with_the_project() {
    let (mut studio, keys, pad) = keys_and_a_pad();
    studio.run(Action::AddNoteLink { from: keys, to: pad });
    let file = studio.folder.join("layered.noot");
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();

    studio.start_empty();
    studio.run(Action::Open(file));
    studio.app.wait();
    assert_eq!(note_links(&studio), [(keys, pad)]);
}
