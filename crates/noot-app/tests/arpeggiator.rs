//! The arpeggiator: a module that turns the notes it is played into a run, which it plays
//! to another module along a note link.

mod common;

use common::*;
use noot_app::{Action, Cursor, Flag, Selected};
use noot_doc::{Id, LinkKind};
use noot_modules::{arp, bounce, sine};

/// A sine wired to the output, and an arpeggiator made for it with "Add an arpeggiator".
/// Returns (studio, the sine, the arpeggiator).
fn a_sine_with_an_arpeggiator() -> (Studio, Id, Id) {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::AddArpeggiatorFor { module: sine });
    let Selected::Module(arpeggiator) = studio.app.view.selected else { panic!("{}", studio.app.status) };
    (studio, sine, arpeggiator)
}

fn note_links(studio: &Studio) -> Vec<(Id, Id)> {
    let links = studio.app.doc().links.iter().filter(|link| link.kind == LinkKind::Note);
    links.map(|link| (link.from, link.to)).collect()
}

/// Which of the notes of the chord of C a stretch of sound is: C, E or G above middle C.
fn note_in(sound: &[f32]) -> char {
    let level = |hz: f32| {
        let turn = |i: usize| std::f32::consts::TAU * hz * i as f32 / RATE as f32;
        let sin: f32 = sound.iter().enumerate().map(|(i, x)| x * turn(i).sin()).sum();
        let cos: f32 = sound.iter().enumerate().map(|(i, x)| x * turn(i).cos()).sum();
        sin * sin + cos * cos
    };
    let notes = [('C', level(261.63)), ('E', level(329.63)), ('G', level(392.0))];
    assert!(notes.iter().any(|(_, level)| *level > 1.0), "there is a note");
    notes.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0
}

/// The note that sounds in each stretch of `step` frames of a sound: one letter for each.
fn run_in(sound: &[f32], step: usize) -> String {
    sound.chunks_exact(step).map(|step| note_in(&step[600..3000])).collect()
}

/// Gives the arpeggiator a pattern with the chord of C on its first row: G, C and E, one on
/// each of the first three tracks, held to the end of the pattern.
fn a_chord_in_a_pattern(studio: &mut Studio, arpeggiator: Id) {
    studio.run(Action::AddPattern(arpeggiator));
    for (track, key) in [7, 0, 4].into_iter().enumerate() {
        studio.run(Action::SetCursor { cursor: Cursor { row: 0, track, part: 0 }, select: false });
        studio.run(Action::EnterNote(key));
    }
}

#[test]
fn add_an_arpeggiator_makes_a_new_arpeggiator_that_plays_the_module_already() {
    let (mut studio, sine, arpeggiator) = a_sine_with_an_arpeggiator();
    let doc = studio.app.doc().clone();
    let (new, at) = (doc.module(arpeggiator).unwrap(), doc.module(sine).unwrap().pos);
    assert_eq!((new.kind.as_str(), new.name.as_str()), ("noot.arp", "Arpeggiator"));
    assert_eq!(note_links(&studio), [(arpeggiator, sine)]);
    assert_eq!(new.pos, [at[0], at[1] - 150.0], "the arpeggiator stands over the module it plays");
    assert_eq!(studio.app.undo_label(), Some("Add Arpeggiator to play Sine"));
    assert_eq!(studio.app.played().map(|module| module.id), Some(arpeggiator), "the note keys play it now");

    // The next one stands beside the first.
    studio.run(Action::AddArpeggiatorFor { module: sine });
    let second = studio.app.doc().modules.last().unwrap().clone();
    assert_eq!((second.name.as_str(), second.pos), ("Arpeggiator 2", [at[0] + 180.0, at[1] - 150.0]));

    // One undo takes an arpeggiator out with its link.
    studio.keys(&["Ctrl+Z", "Ctrl+Z"]);
    assert_eq!(note_links(&studio), []);
    assert!(studio.app.doc().modules.iter().all(|module| module.kind != "noot.arp"));
    studio.keys(&["Ctrl+Shift+Z"]);
    assert_eq!(note_links(&studio), [(arpeggiator, sine)]);
}

#[test]
fn a_new_arpeggiator_holds_its_step_in_beats_however_it_is_added() {
    let (mut studio, _, arpeggiator) = a_sine_with_an_arpeggiator();
    let from_the_list = studio.add("noot.arp");
    for id in [arpeggiator, from_the_list] {
        let beats = &studio.app.doc().module(id).unwrap().beats;
        assert_eq!(beats.get(&arp::STEP), Some(&0.25), "a quarter of a beat: a sixteenth note");
    }
}

#[test]
fn an_arpeggiator_cannot_be_added_for_a_module_that_plays_no_notes() {
    let mut studio = Studio::new();
    let delay = studio.add("noot.delay");
    for (module, said) in [(delay, "Delay plays no notes"), (studio.main_out(), "Main out plays no notes")] {
        studio.run(Action::AddArpeggiatorFor { module });
        assert_eq!(studio.app.status, said);
    }
    assert_eq!(studio.app.doc().modules.len(), 2);
}

#[test]
fn an_arpeggiator_plays_its_module_the_notes_of_a_chord_one_after_another() {
    let (mut studio, _, arpeggiator) = a_sine_with_an_arpeggiator();
    a_chord_in_a_pattern(&mut studio, arpeggiator);
    studio.settle();
    studio.keys(&["Space"]);
    // A step of a quarter of a beat is one row of the pattern.
    assert_eq!(run_in(&studio.sound(8 * ROW), ROW), "CEGCEGCE", "from the lowest note up, and round again");
}

#[test]
fn the_run_of_an_arpeggiator_keeps_time_with_the_song() {
    let (mut studio, _, arpeggiator) = a_sine_with_an_arpeggiator();
    a_chord_in_a_pattern(&mut studio, arpeggiator);
    studio.run(Action::SetTempo { tempo: 60.0, done: true });
    studio.settle();
    studio.keys(&["Space"]);
    assert_eq!(run_in(&studio.sound(12 * ROW), 2 * ROW), "CEGCEG", "at half the tempo, a step is twice as long");
}

#[test]
fn the_settings_of_an_arpeggiator_change_the_run() {
    let (mut studio, _, arpeggiator) = a_sine_with_an_arpeggiator();
    a_chord_in_a_pattern(&mut studio, arpeggiator);
    studio.run(Action::SetParam { module: arpeggiator, param: arp::ORDER, value: arp::AS_PLAYED, done: true });
    studio.settle();
    studio.keys(&["Space"]);
    assert_eq!(run_in(&studio.sound(6 * ROW), ROW), "GCEGCE", "in the order of the tracks");
}

#[test]
fn the_note_keys_play_an_arpeggiator_and_the_run_stops_when_they_are_let_go() {
    let (mut studio, _, _) = a_sine_with_an_arpeggiator();
    studio.settle();
    assert_eq!(peak(&studio.sound(4800)), 0.0);
    // The Z key is C, and the C key is E.
    studio.live.key(0, true);
    studio.live.key(4, true);
    let sound = studio.sound(4 * ROW);
    let first = sound.iter().position(|x| *x != 0.0).unwrap();
    assert_eq!(run_in(&sound[first..], ROW), "CEC");
    studio.live.key(0, false);
    studio.live.key(4, false);
    studio.sound(2 * RATE);
    assert_eq!(peak(&studio.sound(2 * ROW)), 0.0, "no more notes start");
}

#[test]
fn an_arpeggiator_that_is_bypassed_passes_the_chord_on_as_it_is() {
    let (mut studio, _, arpeggiator) = a_sine_with_an_arpeggiator();
    a_chord_in_a_pattern(&mut studio, arpeggiator);
    studio.run(Action::Toggle(arpeggiator, Flag::Bypass));
    assert!(studio.app.doc().module(arpeggiator).unwrap().bypass, "{}", studio.app.status);
    studio.settle();
    studio.keys(&["Space"]);
    // A sine plays one note at a time: the newest, which is the E on the third track.
    assert_eq!(run_in(&studio.sound(4 * ROW), ROW), "EEEE", "the chord is held, and there is no run");
}

// ---- The bouncing ball: the other note effect that plays a module along a note link

#[test]
fn a_new_bouncing_ball_holds_its_first_gap_in_beats_and_plays_the_module_it_is_linked_to() {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    // A note of the sine stops as soon as it is let go.
    studio.run(Action::SetParam { module: sine, param: sine::RELEASE, value: 1.0, done: true });
    let ball = studio.add("noot.bounce");
    assert_eq!(studio.app.doc().module(ball).unwrap().beats.get(&bounce::FIRST_GAP), Some(&1.0), "one beat");
    studio.run(Action::AddNoteLink { from: ball, to: sine });
    assert_eq!(note_links(&studio), [(ball, sine)]);

    // A note on the first row of its pattern, which is four beats long: the ball hits at
    // beats 1, 2, 2.75 and 3.31. A gap of one beat is all sound, then the gaps get shorter.
    studio.run(Action::Select(Selected::Module(ball)));
    studio.run(Action::AddPattern(ball));
    studio.run(Action::EnterNote(0));
    studio.settle();
    studio.run(Action::Play);
    let sound = studio.sound(4 * BEAT);
    let loud = |from: f64, to: f64| peak(&sound[(from * BEAT as f64) as usize..(to * BEAT as f64) as usize]) > 0.05;
    // Each note lasts half of its gap: there is sound after a hit, and none before the next.
    assert!(loud(0.0, 0.4), "the first hit");
    assert!(!loud(0.7, 0.98), "and the silence before the second");
    assert!(loud(1.0, 1.3) && !loud(1.5, 1.73), "the second hit, a beat in");
    assert!(loud(1.75, 1.95) && !loud(2.1, 2.29), "the third, three quarters of a beat later");
    assert!(loud(2.32, 2.45));
}
