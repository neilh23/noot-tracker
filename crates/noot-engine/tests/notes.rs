//! Note links: a module is played what another module is played.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_doc::{Cell, Id, LinkKind, Note, Plays};
use noot_engine::LiveNote;
use noot_module_api::table;
use noot_modules::Sine;

// In a debug build, any allocation inside `assert_no_alloc` aborts the test run.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// The frames in a row of the patterns here: 4 rows to the beat.
const ROW: usize = BEAT / 4;

/// Two sines. The first, the player, is wired to nothing, so it is never heard. The second
/// is wired to the sound card. Returns (rig, the player, the one that is heard).
fn a_player_and_a_sine() -> (Rig, Id, Id) {
    let mut rig = Rig::new();
    let (player, heard) = (rig.add_alone(table::<Sine>()), rig.add(table::<Sine>()));
    (rig, player, heard)
}

fn note_link(rig: &mut Rig, from: Id, to: Id) -> Id {
    rig.edit(|e| e.add_link(LinkKind::Note, (from, 0), (to, 0)).unwrap())
}

/// A pattern of 16 rows with a note on its first row that is let go on its third.
fn a_short_note(rig: &mut Rig, module: Id) {
    let off = Cell { note: Note::Off, ..Cell::default() };
    rig.pattern(module, 16, 4, &[(0, 0, note(57)), (0, 2, off)]);
}

#[test]
fn a_note_link_has_the_far_module_played_what_the_near_one_is_played() {
    let (mut rig, player, _) = a_player_and_a_sine();
    a_short_note(&mut rig, player);
    rig.play();
    assert_eq!(peak(&rig.run(ROW)), 0.0, "the player is wired to nothing, and the other has no notes");

    let (mut rig, player, heard) = a_player_and_a_sine();
    a_short_note(&mut rig, player);
    note_link(&mut rig, player, heard);
    rig.play();
    assert!(peak(&rig.run(ROW)) > 0.4, "the other sine plays the note of the player");
}

#[test]
fn a_note_that_is_passed_on_sounds_at_the_frame_it_would_in_a_pattern_of_the_modules_own() {
    let (mut own, _, heard) = a_player_and_a_sine();
    a_short_note(&mut own, heard);
    own.play();

    let (mut passed_on, player, heard) = a_player_and_a_sine();
    a_short_note(&mut passed_on, player);
    note_link(&mut passed_on, player, heard);
    passed_on.play();
    assert_eq!(passed_on.run(4 * ROW), own.run(4 * ROW), "sample for sample, the note off too");
}

#[test]
fn a_note_played_by_hand_is_passed_on_until_the_key_goes_up() {
    let (mut rig, player, heard) = a_player_and_a_sine();
    note_link(&mut rig, player, heard);
    rig.sync().unwrap();
    rig.run(1024);
    let key = |on| LiveNote { module: player, on, key: 5, step: 69, velocity: 1.0, at: None, slot: 0, effect: None };
    rig.notes.push(key(true)).ok().unwrap();
    assert!(peak(&rig.run(4800)) > 0.4);
    rig.notes.push(key(false)).ok().unwrap();
    // The sine dies away for a while after it is let go.
    rig.run(BEAT * 4);
    assert_eq!(peak(&rig.run(4800)), 0.0);
}

#[test]
fn a_module_lets_go_of_the_notes_it_was_passed_when_the_note_link_is_taken_away() {
    let (mut rig, player, heard) = a_player_and_a_sine();
    let link = note_link(&mut rig, player, heard);
    rig.sync().unwrap();
    rig.run(1024);
    let key_down =
        LiveNote { module: player, on: true, key: 5, step: 69, velocity: 1.0, at: None, slot: 0, effect: None };
    rig.notes.push(key_down).ok().unwrap();
    assert!(peak(&rig.run(4800)) > 0.4);

    rig.edit(|e| e.remove_link(link).unwrap());
    rig.sync().unwrap();
    rig.run(BEAT * 4);
    assert_eq!(peak(&rig.run(4800)), 0.0, "the key is still down, and its note off would never come");
}

#[test]
fn a_note_passed_on_is_let_go_when_modules_were_added_while_it_sounded() {
    let (mut rig, player, heard) = a_player_and_a_sine();
    note_link(&mut rig, player, heard);
    rig.sync().unwrap();
    rig.run(1024);
    let key = |on| LiveNote { module: player, on, key: 5, step: 69, velocity: 1.0, at: None, slot: 0, effect: None };
    rig.notes.push(key(true)).ok().unwrap();
    rig.run(4800);

    rig.add(table::<Sine>());
    rig.sync().unwrap();
    assert!(peak(&rig.run(4800)) > 0.4, "the note sounds on");
    rig.notes.push(key(false)).ok().unwrap();
    rig.run(BEAT * 4);
    assert_eq!(peak(&rig.run(4800)), 0.0);
}

#[test]
fn a_note_link_that_is_muted_passes_nothing_on() {
    let (mut rig, player, heard) = a_player_and_a_sine();
    a_short_note(&mut rig, player);
    let link = note_link(&mut rig, player, heard);
    rig.edit(|e| e.change_link(link, |link| link.muted = true).unwrap());
    rig.play();
    assert_eq!(peak(&rig.run(ROW)), 0.0);
}

#[test]
fn a_note_that_is_passed_on_is_kept_apart_from_the_notes_of_the_module_it_goes_to() {
    let (mut rig, player, heard) = a_player_and_a_sine();
    // Both have a note in their first track. The player lets go of its own on the third row.
    a_short_note(&mut rig, player);
    rig.pattern(heard, 16, 4, &[(0, 0, note(57))]);
    note_link(&mut rig, player, heard);
    rig.play();
    rig.run(3 * ROW);
    assert!(peak(&rig.run(8 * ROW)[7 * ROW..]) > 0.4, "the note of its own pattern is still held");
}

#[test]
fn note_links_that_go_round_in_a_ring_are_refused() {
    let (mut rig, player, heard) = a_player_and_a_sine();
    note_link(&mut rig, player, heard);
    note_link(&mut rig, heard, player);
    let refused = rig.sync().unwrap_err();
    assert!(refused.contains("the links make a loop"), "{refused}");
}

// ---- Note effects: a module that sends notes out

/// A note effect that sends what it is played on an octave up, with a note link to a sine
/// that is wired to the sound card. Returns (rig, the note effect, the sine).
fn an_octave_up_and_a_sine() -> (Rig, Id, Id) {
    let mut rig = Rig::new();
    let (effect, heard) = (rig.add_alone(table::<OctaveUp>()), rig.add(table::<Sine>()));
    note_link(&mut rig, effect, heard);
    (rig, effect, heard)
}

/// What a sine plays from a pattern of its own: this note on the first row, let go on the
/// third.
fn a_sine_playing(step: i32) -> Vec<f32> {
    let mut rig = Rig::new();
    let sine = rig.add(table::<Sine>());
    let off = Cell { note: Note::Off, ..Cell::default() };
    rig.pattern(sine, 16, 4, &[(0, 0, note(step)), (0, 2, off)]);
    rig.play();
    rig.run(4 * ROW)
}

#[test]
fn a_note_effect_has_the_far_module_played_what_it_sends_out_and_not_what_it_is_played() {
    // The note effect is played the A below middle C, which is note 57.
    let (mut rig, effect, _) = an_octave_up_and_a_sine();
    a_short_note(&mut rig, effect);
    rig.play();
    assert_eq!(rig.run(4 * ROW), a_sine_playing(69), "the A above, sample for sample, and the note off too");
}

#[test]
fn what_a_note_effect_sends_out_reaches_every_module_its_note_links_lead_to() {
    let (mut rig, effect, _) = an_octave_up_and_a_sine();
    let other = rig.add(table::<Sine>());
    note_link(&mut rig, effect, other);
    a_short_note(&mut rig, effect);
    rig.play();
    let (two, one) = (rig.run(4 * ROW), a_sine_playing(69));
    assert!((peak(&two) / peak(&one) - 2.0).abs() < 1e-3, "two sines in step are twice as loud as one");
}

#[test]
fn one_note_effect_can_play_another() {
    let (mut rig, effect, _) = an_octave_up_and_a_sine();
    let first = rig.add_alone(table::<OctaveUp>());
    note_link(&mut rig, first, effect);
    a_short_note(&mut rig, first);
    rig.play();
    assert_eq!(rig.run(4 * ROW), a_sine_playing(81), "two octaves up");
}

#[test]
fn a_note_effect_that_is_bypassed_passes_on_what_it_is_played() {
    let (mut rig, effect, _) = an_octave_up_and_a_sine();
    a_short_note(&mut rig, effect);
    rig.edit(|e| e.change_module(effect, |m| m.bypass = true).unwrap());
    rig.play();
    assert_eq!(rig.run(4 * ROW), a_sine_playing(57));
}

#[test]
fn the_far_module_lets_go_of_its_notes_when_a_note_effect_is_bypassed_while_they_sound() {
    let (mut rig, effect, _) = an_octave_up_and_a_sine();
    rig.sync().unwrap();
    rig.run(1024);
    let key_down =
        LiveNote { module: effect, on: true, key: 5, step: 57, velocity: 1.0, at: None, slot: 0, effect: None };
    rig.notes.push(key_down).ok().unwrap();
    assert!(peak(&rig.run(4800)) > 0.4);

    rig.edit(|e| e.change_module(effect, |m| m.bypass = true).unwrap());
    rig.sync().unwrap();
    rig.run(BEAT * 4);
    assert_eq!(peak(&rig.run(4800)), 0.0, "the note off that the effect would send does not reach it any more");
}

// ---- Modules that play one part

/// Two sines that go to the output, in a group whose patterns play both.
fn two_sines_in_a_group() -> (Rig, Id, Id, Id) {
    let mut rig = Rig::new();
    let (one, other) = (rig.add(table::<Sine>()), rig.add(table::<Sine>()));
    let group = rig.edit(|e| {
        let group = e.add_group("Pad", &[one, other]).unwrap();
        e.set_plays(one, Plays::Part(group)).unwrap();
        e.set_plays(other, Plays::Part(group)).unwrap();
        group
    });
    (rig, one, other, group)
}

/// A pattern of the group with the A above middle C for one row.
fn a_short_note_for_the_group(rig: &mut Rig, group: Id) {
    rig.edit(|e| {
        let pattern = e.add_pattern(group, "Pattern", 16, 4, 1).unwrap();
        e.set_cells(pattern, 0, vec![(0, note(69)), (1, Cell { note: Note::Off, ..Cell::default() })]).unwrap();
        e.set_looped(group, Some(pattern)).unwrap();
    });
}

/// How many times as loud this is as one sine that plays the note.
fn times_one_sine(sound: &[f32]) -> f32 {
    peak(sound) / peak(&a_sine_playing(69))
}

#[test]
fn the_pattern_of_a_group_plays_every_module_that_plays_its_part() {
    let (mut rig, _, other, group) = two_sines_in_a_group();
    a_short_note_for_the_group(&mut rig, group);
    rig.play();
    let both = times_one_sine(&rig.run(4 * ROW));
    assert!((both - 2.0).abs() < 1e-3, "two sines in step: {both}");

    // One that plays its own part, or none, is silent: it has no patterns.
    for plays in [Plays::Own, Plays::Nothing] {
        let (mut rig, _, _, group) = two_sines_in_a_group();
        a_short_note_for_the_group(&mut rig, group);
        rig.edit(|e| e.set_plays(other, plays).unwrap());
        rig.play();
        let one = times_one_sine(&rig.run(4 * ROW));
        assert!((one - 1.0).abs() < 1e-3, "{plays:?}: {one}");
    }
}

#[test]
fn a_block_of_the_song_on_the_lane_of_a_group_plays_every_module_that_plays_its_part() {
    let (mut rig, _, _, group) = two_sines_in_a_group();
    a_short_note_for_the_group(&mut rig, group);
    let pattern = rig.doc.looped(group).unwrap();
    rig.block(pattern, 0, 4);
    rig.play_song();
    let both = times_one_sine(&rig.run(4 * ROW));
    assert!((both - 2.0).abs() < 1e-3, "{both}");
}

#[test]
fn a_note_played_by_hand_is_played_to_every_module_of_the_part_and_a_note_link_only_to_its_far_end() {
    let (mut rig, one, ..) = two_sines_in_a_group();
    let first = noot_engine::parts(&rig.doc).into_iter().find(|(_, players)| players.len() == 2).unwrap().1[0];
    assert_eq!(first, one);
    rig.sync().unwrap();
    rig.run(1024);
    let key = |module: Id, on: bool| LiveNote {
        module,
        on,
        key: 5,
        step: 69,
        velocity: 1.0,
        at: None,
        slot: 0,
        effect: None,
    };
    rig.notes.push(key(first, true)).ok().unwrap();
    let both = peak(&rig.run(4800));
    rig.notes.push(key(first, false)).ok().unwrap();
    rig.run(BEAT * 4);
    assert_eq!(peak(&rig.run(4800)), 0.0, "the key going up reached both");

    // A player outside the group with a note link to the first sine plays that one alone.
    let player = rig.add_alone(table::<Sine>());
    note_link(&mut rig, player, one);
    rig.sync().unwrap();
    rig.run(1024);
    rig.notes.push(key(player, true)).ok().unwrap();
    let alone = peak(&rig.run(4800));
    assert!((both / alone - 2.0).abs() < 1e-2, "{both} and {alone}");
}

#[test]
fn a_modulator_plays_the_same_part_as_the_module_it_moves() {
    use noot_modules::Envelope;
    let mut rig = Rig::new();
    // The sine is there first, and the envelope runs before it, as it moves its level.
    let (sine, envelope) = (rig.add(table::<Sine>()), rig.add_alone(table::<Envelope>()));
    rig.edit(|e| {
        e.add_link(LinkKind::Control, (envelope, 0), (sine, 0)).unwrap();
        e.set_plays(envelope, Plays::Part(sine)).unwrap();
    });
    a_short_note(&mut rig, sine);
    let parts = noot_engine::parts(&rig.doc);
    assert!(parts.contains(&(sine, vec![envelope, sine])), "the envelope is played first: {parts:?}");
    rig.play();
    assert!(peak(&rig.run(4 * ROW)) > 0.1, "the sine is played its pattern");
    assert!(rig.controller.value(sine, 0).unwrap() != 0.5, "and the envelope has moved its level");
}

#[test]
fn a_module_lets_go_of_its_notes_when_it_is_given_another_part_while_they_sound() {
    for plays in [Plays::Own, Plays::Nothing] {
        let (mut rig, one, other, group) = two_sines_in_a_group();
        // A note that is held for the whole of the pattern.
        rig.edit(|e| {
            let pattern = e.add_pattern(group, "Pattern", 64, 4, 1).unwrap();
            e.set_cells(pattern, 0, vec![(0, note(69))]).unwrap();
            e.set_looped(group, Some(pattern)).unwrap();
        });
        rig.play();
        assert!(peak(&rig.run(4 * ROW)) > 0.9, "both sound");
        rig.edit(|e| {
            e.set_plays(one, plays).unwrap();
            e.set_plays(other, plays).unwrap();
        });
        rig.sync().unwrap();
        rig.run(BEAT * 4);
        assert_eq!(peak(&rig.run(4 * ROW)), 0.0, "{plays:?}: neither plays the part of the group any more");
    }
}
