//! VocalNoot in a project: the words in its slots, the slot each track sings, words
//! that are put right, and what the pattern editor shows of what is sung.

mod common;

use common::*;
use noot_app::{Action, Cursor, Tab};
use noot_doc::Id;
use noot_modules::vocal;

/// A VocalNoot wired to the output, with an empty pattern in the editor.
fn with_a_pattern() -> (Studio, Id) {
    let mut studio = Studio::new();
    let singer = studio.add_wired("noot.vocal");
    // A new VocalNoot sings a syllable for each note. The tests here say how each slot is
    // sung, so all of them start as lines.
    studio.run(Action::SingAllByNote { module: singer, on: false });
    studio.run(Action::AddPattern(singer));
    studio.run(Action::ShowTab(Tab::Pattern));
    (studio, singer)
}

fn words(studio: &mut Studio, module: Id, slot: usize, text: &str) {
    studio.run(Action::SetWords { module, slot, text: text.into(), done: true });
}

/// Types a note key into a row of a track.
fn note(studio: &mut Studio, track: usize, row: u32, key: u32) {
    studio.run(Action::SetCursor { cursor: Cursor { row, track, part: 0 }, select: false });
    studio.run(Action::EnterNote(key));
}

/// The Sung column of a track of the pattern in the editor: each row with something in it.
fn sung_column(studio: &Studio, track: usize) -> Vec<(u32, String)> {
    let pattern = studio.app.pattern().unwrap();
    studio.app.sung_in(pattern, track).into_iter().collect()
}

fn column(rows: &[(u32, &str)]) -> Vec<(u32, String)> {
    rows.iter().map(|(row, letters)| (*row, letters.to_string())).collect()
}

#[test]
fn a_new_vocalnoot_keeps_its_steps_in_time_with_the_song_and_its_box_has_four_knobs() {
    let mut studio = Studio::new();
    let singer = studio.add("noot.vocal");
    let knobs = studio.app.descriptor("noot.vocal").unwrap().params.as_slice();
    let module = studio.app.doc().module(singer).unwrap().clone();
    let on_the_box: Vec<&str> = module.small.iter().map(|p| knobs[*p].name.as_str()).collect();
    assert_eq!((module.name.as_str(), on_the_box), ("VocalNoot", vec!["size", "effort", "morph", "overtone"]));
    assert_eq!(module.beats.get(&vocal::STEP), Some(&0.25), "a step is a quarter of a beat");
    assert_eq!(studio.app.text_slots(&module), 16);
}

#[test]
fn the_note_keys_sing_and_a_slot_with_no_words_sings_ah() {
    let mut studio = Studio::new();
    studio.add_wired("noot.vocal");
    studio.settle();
    studio.live.key(0, true);
    assert!(peak(&studio.sound(4800)) > 0.05, "the Z key is down");
    studio.live.key(0, false);
    studio.sound(RATE);
    assert_eq!(peak(&studio.sound(4800)), 0.0, "and up again");
}

#[test]
fn lyrics_fill_the_slots_a_line_for_each_and_are_one_step_to_undo() {
    let mut studio = Studio::new();
    let singer = studio.add("noot.vocal");
    words(&mut studio, singer, 0, "old words");
    // Lines as they are pasted from somewhere else: with spaces at their ends, an empty line
    // between two verses, and empty lines after the last.
    let pasted = "Twinkle twinkle  \r\nlittle star\r\n\r\n  How I wonder\n\n\n";
    studio.run(Action::SetLyrics { module: singer, text: pasted.into() });
    let text = |studio: &Studio| studio.app.doc().module(singer).unwrap().text.clone();
    assert_eq!(text(&studio), ["Twinkle twinkle", "little star", "", "How I wonder"]);
    assert_eq!(studio.app.undo_label(), Some("Change the lyrics of VocalNoot"));
    studio.run(Action::Undo);
    assert_eq!(text(&studio), ["old words"]);
    studio.run(Action::Redo);

    // Lyrics that are the same as the slots are no step to undo.
    words(&mut studio, singer, 4, "up above");
    let same = text(&studio).join("\n");
    studio.run(Action::SetLyrics { module: singer, text: same });
    assert_eq!(studio.app.undo_label(), Some("Change the words of slot 5 of VocalNoot"));

    // There are 16 slots: lines after the sixteenth are left out.
    let long: Vec<String> = (1..=20).map(|line| format!("line {line}")).collect();
    studio.run(Action::SetLyrics { module: singer, text: long.join("\n") });
    assert_eq!(text(&studio), long[..16]);
}

#[test]
fn the_words_of_a_slot_are_kept_with_the_module_and_all_of_the_typing_is_one_step_to_undo() {
    let mut studio = Studio::new();
    let singer = studio.add("noot.vocal");
    let text = |studio: &Studio| studio.app.doc().module(singer).unwrap().text.clone();
    for (typed, done) in [("H", false), ("He", false), ("Hello", true)] {
        studio.run(Action::SetWords { module: singer, slot: 2, text: typed.into(), done });
    }
    assert_eq!(text(&studio), ["", "", "Hello"], "the third slot");
    assert_eq!(studio.app.undo_label(), Some("Change the words of slot 3 of VocalNoot"));
    studio.run(Action::Undo);
    assert!(text(&studio).is_empty());

    // A slot that is emptied again leaves nothing behind.
    words(&mut studio, singer, 2, "Hello");
    words(&mut studio, singer, 2, "");
    assert!(text(&studio).is_empty());
}

#[test]
fn the_reading_of_a_slot_says_how_each_word_will_be_sung() {
    let mut studio = Studio::new();
    let singer = studio.add("noot.vocal");
    words(&mut studio, singer, 0, "Hello zorblat");
    let module = studio.app.doc().module(singer).unwrap();
    let read: Vec<(String, String, bool)> = studio
        .app
        .sung(module, 0)
        .words
        .iter()
        .map(|word| (word.letters.clone(), noot_sung::spelled_out(&word.syllables), word.by_rule))
        .collect();
    assert_eq!(read[0], ("Hello".into(), "h uh - l oh".into(), false), "the dictionary has it");
    assert_eq!((read[1].0.as_str(), read[1].2), ("zorblat", true), "this one is a guess by the spelling rules");
}

#[test]
fn a_word_that_was_read_wrongly_is_put_right_for_every_module_that_sings() {
    let mut studio = Studio::new();
    let (one, other) = (studio.add("noot.vocal"), studio.add("noot.vocal"));
    words(&mut studio, one, 0, "Miku");
    words(&mut studio, other, 5, "Hello Miku");
    let read = |studio: &Studio, module: Id, slot: usize| {
        let sung = studio.app.sung(studio.app.doc().module(module).unwrap(), slot);
        noot_sung::spelled_out(&sung.words.last().unwrap().syllables)
    };
    assert_eq!(read(&studio, one, 0), "m eye - k y oo", "as the spelling rules have it");

    studio.run(Action::SayAs { word: "Miku".into(), sounds: "m ee - k oo".into() });
    assert_eq!(studio.app.doc().said.get("miku").map(String::as_str), Some("m ee - k oo"));
    assert_eq!((read(&studio, one, 0), read(&studio, other, 5)), ("m ee - k oo".into(), "m ee - k oo".into()));

    // What has no sounds in it is not kept.
    studio.run(Action::SayAs { word: "Hello".into(), sounds: "???".into() });
    assert_eq!(studio.app.doc().said.len(), 1);
    assert!(studio.app.status.contains("has no sounds in it"), "{}", studio.app.status);

    // With no sounds, the program reads the word by itself again.
    studio.run(Action::SayAs { word: "Miku".into(), sounds: String::new() });
    assert!(studio.app.doc().said.is_empty());
    assert_eq!(read(&studio, one, 0), "m eye - k y oo");
    studio.run(Action::Undo);
    assert_eq!(read(&studio, one, 0), "m ee - k oo");
}

#[test]
fn a_track_sings_the_slot_of_its_own_number_until_it_is_given_another() {
    let (mut studio, singer) = with_a_pattern();
    let slot_of = |studio: &Studio, track: usize| {
        let module = studio.app.doc().module(singer).unwrap();
        (studio.app.track_slot(module, track), module.sings.clone())
    };
    assert_eq!(slot_of(&studio, 1), (Some(1), vec![]));

    // Two tracks with the same slot sing it in harmony.
    studio.run(Action::SingSlot { module: singer, track: 1, slot: 0 });
    assert_eq!(slot_of(&studio, 1), (Some(0), vec![0, 0]));
    assert_eq!(slot_of(&studio, 2).0, Some(2), "the other tracks are as they were");

    studio.run(Action::SingSlot { module: singer, track: 1, slot: 1 });
    assert_eq!(slot_of(&studio, 1), (Some(1), vec![]), "back to its own, nothing is kept");
}

/// The phrase of the design: 16 steps, with a comma, a silence of three steps and a slide.
const PHRASE: &str = "He[C4:3]llo[E4:1], my[C4:2] name[G4:2] is[D4:1] [:3]Miku[E4-F4:3]";

#[test]
fn the_sung_column_shows_the_row_each_syllable_of_a_line_starts_in() {
    // Four rows to the beat, so a step of a quarter of a beat is one row. The comma after
    // "Hello" is a pause of one step, in which the singer takes a breath.
    let (mut studio, singer) = with_a_pattern();
    words(&mut studio, singer, 0, PHRASE);
    note(&mut studio, 0, 8, 0);
    let after_it = [(13, "my"), (15, "name"), (17, "is"), (21, "Mi"), (22, "ku")];
    assert_eq!(sung_column(&studio, 0), column(&[&[(8, "He"), (11, "llo"), (12, "(breath)")], &after_it[..]].concat()));

    // With eight rows to the beat the note is at row 16, and a step is two rows.
    studio.run(Action::SetRowsPerBeat(8));
    assert_eq!(sung_column(&studio, 0)[..4], column(&[(16, "He"), (22, "llo"), (24, "(breath)"), (26, "my")]));

    // A step that is not held in beats is so many milliseconds: 250 is half a beat at the
    // 120 beats a minute of a new project, which is four of these rows.
    studio.run(Action::HoldInBeats { module: singer, param: vocal::STEP, on: false });
    studio.run(Action::SetParam { module: singer, param: vocal::STEP, value: 250.0, done: true });
    assert_eq!(sung_column(&studio, 0)[..4], column(&[(16, "He"), (28, "llo"), (32, "(breath)"), (36, "my")]));
}

#[test]
fn a_held_line_shows_what_is_in_its_round_brackets_at_the_row_the_note_is_let_go() {
    let (mut studio, singer) = with_a_pattern();
    words(&mut studio, singer, 0, "Ooh(Aah)");
    note(&mut studio, 0, 0, 0);
    assert_eq!(sung_column(&studio, 0), column(&[(0, "Ooh")]), "held to the end of the pattern");

    studio.run(Action::SetCursor { cursor: Cursor { row: 12, track: 0, part: 0 }, select: false });
    studio.run(Action::NoteOff);
    assert_eq!(sung_column(&studio, 0), column(&[(0, "Ooh"), (12, "Aah")]));

    // A note that slides carries on with the line, and a plain note starts it again.
    note(&mut studio, 0, 4, 2);
    assert_eq!(sung_column(&studio, 0), column(&[(0, "Ooh"), (4, "Ooh"), (12, "Aah")]));
    studio.run(Action::SetCursor { cursor: Cursor { row: 4, track: 0, part: 3 }, select: false });
    studio.run(Action::Type(vocal::SLIDE));
    assert_eq!(sung_column(&studio, 0), column(&[(0, "Ooh"), (12, "Aah")]));
}

#[test]
fn each_track_shows_the_slot_it_sings_and_a_slot_with_no_words_shows_ah() {
    let (mut studio, singer) = with_a_pattern();
    studio.run(Action::SetTracks(2));
    words(&mut studio, singer, 1, "La");
    note(&mut studio, 0, 0, 0);
    note(&mut studio, 1, 2, 0);
    assert_eq!(sung_column(&studio, 0), column(&[(0, "ah")]));
    assert_eq!(sung_column(&studio, 1), column(&[(2, "La")]));

    // Fixed, the key says which slot: the first key is middle C, and the next key up sings slot 2.
    studio.run(Action::SetParam { module: singer, param: vocal::PLAYED, value: vocal::FIXED, done: true });
    note(&mut studio, 0, 0, 1);
    assert_eq!(sung_column(&studio, 0), column(&[(0, "La")]));
}

#[test]
fn a_module_that_does_not_sing_has_no_sung_column() {
    let mut studio = Studio::new();
    let synth = studio.add_wired("noot.synth");
    studio.run(Action::AddPattern(synth));
    note(&mut studio, 0, 0, 0);
    assert!(sung_column(&studio, 0).is_empty());
}

#[test]
fn the_note_keys_sing_the_slot_of_the_track_the_cursor_is_in_or_the_slot_the_full_view_shows() {
    // The first slot has no words, so it sings "ah". The second has one step of silence.
    let (mut studio, singer) = with_a_pattern();
    studio.run(Action::SetTracks(2));
    words(&mut studio, singer, 1, ".");
    let heard = |studio: &mut Studio| {
        studio.settle();
        studio.live.key(0, true);
        let level = peak(&studio.sound(4800));
        studio.live.key(0, false);
        studio.sound(RATE);
        level
    };
    studio.run(Action::SetCursor { cursor: Cursor { row: 0, track: 0, part: 0 }, select: false });
    assert!(heard(&mut studio) > 0.05, "the first track sings the first slot");
    studio.run(Action::SetCursor { cursor: Cursor { row: 0, track: 1, part: 0 }, select: false });
    assert_eq!(heard(&mut studio), 0.0, "and the second track the second");

    studio.run(Action::ShowTab(Tab::Modules));
    assert!(heard(&mut studio) > 0.05, "outside the pattern editor, the slot the full view shows");
    studio.run(Action::SelectSlot(1));
    assert_eq!(heard(&mut studio), 0.0);
}

#[test]
fn a_line_written_in_a_slot_is_sung_by_one_note_of_a_pattern() {
    let (mut studio, singer) = with_a_pattern();
    words(&mut studio, singer, 0, "La[C4:2] la[E4:2]");
    note(&mut studio, 0, 0, 0);
    studio.settle();
    studio.run(Action::Play);
    let sound = studio.sound(8 * ROW);
    assert!(peak(&sound[..4 * ROW]) > 0.05, "four steps of the line");
    assert!(peak(&sound[7 * ROW..]) < 0.01, "and then it is over");
}

// ---- A note for each syllable

/// Types an effect into a row of a track: its letter and its number.
fn effect(studio: &mut Studio, track: usize, row: u32, typed: &str) {
    studio.run(Action::SetCursor { cursor: Cursor { row, track, part: 3 }, select: false });
    typed.chars().for_each(|key| studio.run(Action::Type(key)));
}

/// A VocalNoot whose first slot has these words and is sung one syllable for each note.
fn with_words_by_note(text: &str) -> (Studio, Id) {
    let (mut studio, singer) = with_a_pattern();
    words(&mut studio, singer, 0, text);
    studio.run(Action::SingByNote { module: singer, slot: 0, on: true });
    (studio, singer)
}

#[test]
fn a_new_singer_sings_every_slot_a_syllable_for_each_note_and_one_step_sets_them_all() {
    for kind in ["noot.vocal", "noot.uta"] {
        let mut studio = Studio::new();
        let singer = studio.add(kind);
        let by_note = |studio: &Studio| studio.app.doc().module(singer).unwrap().by_note.clone();
        assert_eq!(by_note(&studio), (0..16).collect::<Vec<usize>>(), "{kind}");

        studio.run(Action::SingAllByNote { module: singer, on: false });
        assert!(by_note(&studio).is_empty(), "{kind}");
        assert!(studio.app.undo_label().unwrap().starts_with("Sing every slot of "), "{kind}");
        studio.run(Action::SingByNote { module: singer, slot: 3, on: true });
        studio.run(Action::SingAllByNote { module: singer, on: true });
        assert_eq!(by_note(&studio), (0..16).collect::<Vec<usize>>(), "{kind}");
        // Nothing to change is no step to undo.
        studio.run(Action::SingAllByNote { module: singer, on: true });
        studio.run(Action::Undo);
        assert_eq!(by_note(&studio), [3], "{kind}");
    }
}

#[test]
fn a_slot_is_set_to_be_sung_a_syllable_for_each_note_and_back_to_a_line() {
    let (mut studio, singer) = with_a_pattern();
    let by_note = |studio: &Studio| studio.app.doc().module(singer).unwrap().by_note.clone();
    studio.run(Action::SingByNote { module: singer, slot: 2, on: true });
    studio.run(Action::SingByNote { module: singer, slot: 0, on: true });
    assert_eq!(by_note(&studio), [0, 2]);
    assert_eq!(studio.app.undo_label(), Some("Sing slot 1 of VocalNoot a syllable for each note"));

    studio.run(Action::SingByNote { module: singer, slot: 2, on: false });
    assert_eq!(by_note(&studio), [0]);
    assert_eq!(studio.app.undo_label(), Some("Sing slot 3 of VocalNoot as a line"));
    studio.run(Action::Undo);
    assert_eq!(by_note(&studio), [0, 2]);
}

#[test]
fn the_sung_column_shows_the_syllable_of_each_note_and_the_line_starts_again_after_its_last() {
    // The marks and the full stop of the line do not count: the pattern has the tune.
    let (mut studio, singer) = with_words_by_note("He[C4:3]llo. my name");
    for (key, row) in [0, 2, 3, 6, 9].into_iter().enumerate() {
        note(&mut studio, 0, row, key as u32);
    }
    assert_eq!(sung_column(&studio, 0), column(&[(0, "He"), (2, "llo"), (3, "my"), (6, "name"), (9, "He")]));

    // Set to stop, the note after the last syllable sings nothing.
    studio.run(Action::SetParam { module: singer, param: vocal::AFTER, value: vocal::STOP, done: true });
    assert_eq!(sung_column(&studio, 0), column(&[(0, "He"), (2, "llo"), (3, "my"), (6, "name")]));
}

#[test]
fn a_comma_is_a_syllable_of_its_own_where_each_note_sings_one_and_is_shown_as_a_breath() {
    let (mut studio, singer) = with_words_by_note("La, la");
    for row in [0, 2, 4, 6] {
        note(&mut studio, 0, row, 0);
    }
    assert_eq!(sung_column(&studio, 0), column(&[(0, "La"), (2, "(breath)"), (4, "la"), (6, "La")]));

    // With the breaths at nothing no breath is taken, and the comma is no syllable.
    studio.run(Action::SetParam { module: singer, param: vocal::BREATHS, value: 0.0, done: true });
    assert_eq!(sung_column(&studio, 0), column(&[(0, "La"), (2, "la"), (4, "La"), (6, "la")]));
}

#[test]
fn the_sung_column_shows_a_breath_in_the_row_that_the_pause_of_a_comma_starts_in() {
    // A line: "la" for two steps, a pause of two with a breath, "la" for one step, a silent
    // pause of one, and "la". A step is one row.
    let (mut studio, singer) = with_a_pattern();
    words(&mut studio, singer, 0, "La[:2],[:2] la[:1]. la");
    note(&mut studio, 0, 0, 0);
    assert_eq!(sung_column(&studio, 0), column(&[(0, "La"), (2, "(breath)"), (4, "la"), (6, "la")]));

    studio.run(Action::SetParam { module: singer, param: vocal::BREATHS, value: 0.0, done: true });
    assert_eq!(sung_column(&studio, 0), column(&[(0, "La"), (4, "la"), (6, "la")]));
}

#[test]
fn a_note_that_slides_keeps_its_syllable_and_the_syllable_effect_goes_to_one_by_its_number() {
    let (mut studio, _) = with_words_by_note("Hello my name");
    for row in [0, 2, 4, 6] {
        note(&mut studio, 0, row, 0);
    }
    effect(&mut studio, 0, 2, "G");
    assert_eq!(sung_column(&studio, 0), column(&[(0, "He"), (4, "llo"), (6, "my")]));

    // "name" is the fourth syllable. The line has no fifth, so the note after it starts again.
    effect(&mut studio, 0, 4, "Y04");
    assert_eq!(sung_column(&studio, 0), column(&[(0, "He"), (4, "name"), (6, "He")]));
}

#[test]
fn two_tracks_that_sing_the_same_words_each_keep_their_own_place_in_them() {
    let (mut studio, singer) = with_words_by_note("Hello my name");
    studio.run(Action::SetTracks(2));
    studio.run(Action::SingSlot { module: singer, track: 1, slot: 0 });
    for (track, row) in [(0, 0), (0, 2), (0, 4), (1, 4), (1, 6)] {
        note(&mut studio, track, row, 0);
    }
    assert_eq!(sung_column(&studio, 0), column(&[(0, "He"), (2, "llo"), (4, "my")]));
    assert_eq!(sung_column(&studio, 1), column(&[(4, "He"), (6, "llo")]), "the second track comes in later");
}

#[test]
fn a_slot_with_no_words_shows_ah_for_each_note_and_fixed_slots_are_sung_as_lines() {
    let (mut studio, singer) = with_words_by_note("");
    note(&mut studio, 0, 0, 0);
    note(&mut studio, 0, 4, 0);
    assert_eq!(sung_column(&studio, 0), column(&[(0, "ah"), (4, "ah")]));

    // Fixed, a key sings the line of its slot: there is no track to walk through the words.
    words(&mut studio, singer, 0, "La[C4:1] la[C4:1]");
    studio.run(Action::SetParam { module: singer, param: vocal::PLAYED, value: vocal::FIXED, done: true });
    assert_eq!(sung_column(&studio, 0), column(&[(0, "La"), (1, "la"), (4, "La"), (5, "la")]));
}

#[test]
fn a_pattern_sings_a_syllable_for_each_note_and_starts_the_words_again_each_time_round() {
    // One syllable, and the track stops after the last: the second note of the pattern has
    // nothing to sing, and the first note sings again when the pattern comes round.
    let (mut studio, singer) = with_words_by_note("La");
    studio.run(Action::SetParam { module: singer, param: vocal::AFTER, value: vocal::STOP, done: true });
    studio.run(Action::SetParam { module: singer, param: vocal::RELEASE, value: 20.0, done: true });
    studio.run(Action::SetRows(8));
    note(&mut studio, 0, 0, 0);
    note(&mut studio, 0, 4, 0);
    studio.settle();
    studio.run(Action::Play);
    let sound = studio.sound(12 * ROW);
    assert!(peak(&sound[ROW..4 * ROW]) > 0.05, "the first note sings the syllable");
    assert!(peak(&sound[6 * ROW..8 * ROW]) < 0.001, "the second has none left");
    assert!(peak(&sound[9 * ROW..]) > 0.05, "and at the top of the pattern the words start again");
}

// ---- More than one slot in a track

#[test]
fn one_track_sings_several_slots_with_an_effect_that_changes_the_slot_on_the_way() {
    let (mut studio, singer) = with_a_pattern();
    words(&mut studio, singer, 0, "La[C4:1] la[C4:1]");
    words(&mut studio, singer, 2, "Hello my name");
    studio.run(Action::SingByNote { module: singer, slot: 2, on: true });
    for row in [0, 4, 6, 8, 10, 12] {
        note(&mut studio, 0, row, 0);
    }
    // A line, and then a slot where each note sings a syllable. W with the same number starts
    // its words again. W00 goes back to the slot of the track.
    effect(&mut studio, 0, 3, "W03");
    effect(&mut studio, 0, 8, "W03");
    effect(&mut studio, 0, 11, "W00");
    let sung = [(0, "La"), (1, "la"), (4, "He"), (6, "llo"), (8, "He"), (10, "llo"), (12, "La"), (13, "la")];
    assert_eq!(sung_column(&studio, 0), column(&sung));
}

#[test]
fn a_note_goes_to_another_slot_and_to_a_syllable_of_it_with_two_effects_in_its_row() {
    let (mut studio, singer) = with_a_pattern();
    words(&mut studio, singer, 0, "La la la");
    words(&mut studio, singer, 1, "Hello my name");
    studio.run(Action::SingAllByNote { module: singer, on: true });
    studio.run(Action::SetEffectColumns(2));
    for row in [0, 2, 4] {
        note(&mut studio, 0, row, 0);
    }
    // In the second row with a note: slot 2 in the first effect column, and its third syllable
    // in the second.
    effect(&mut studio, 0, 2, "W02");
    studio
        .run(Action::SetCursor { cursor: Cursor { row: 2, track: 0, part: noot_app::effect_part(1) }, select: false });
    "Y03".chars().for_each(|key| studio.run(Action::Type(key)));
    assert_eq!(sung_column(&studio, 0), column(&[(0, "La"), (2, "my"), (4, "name")]));
    // The effect that changes the slot can be in the second column as well.
    studio
        .run(Action::SetCursor { cursor: Cursor { row: 4, track: 0, part: noot_app::effect_part(1) }, select: false });
    "W01".chars().for_each(|key| studio.run(Action::Type(key)));
    assert_eq!(sung_column(&studio, 0), column(&[(0, "La"), (2, "my"), (4, "La")]));
}

#[test]
fn a_slot_with_a_number_that_is_too_high_is_the_last_one_and_fixed_slots_do_not_change() {
    let (mut studio, singer) = with_a_pattern();
    words(&mut studio, singer, 15, "Ooh");
    effect(&mut studio, 0, 0, "W40");
    note(&mut studio, 0, 1, 0);
    assert_eq!(sung_column(&studio, 0), column(&[(1, "Ooh")]));
    studio.run(Action::SetParam { module: singer, param: vocal::PLAYED, value: vocal::FIXED, done: true });
    assert_eq!(sung_column(&studio, 0), column(&[(1, "ah")]), "the key says which slot");
}

#[test]
fn a_comma_in_the_words_is_a_breath_when_a_pattern_plays_them_and_a_full_stop_is_silent() {
    // "La" for two steps, a pause of four steps, and "la" again. A step is a quarter of a
    // beat, which is 6000 frames: the pause is from 12,000 frames to 36,000.
    let in_the_pause = |mark: &str| {
        let (mut studio, singer) = with_a_pattern();
        words(&mut studio, singer, 0, &format!("La[:2]{mark}[:4] la"));
        note(&mut studio, 0, 0, 0);
        studio.settle();
        studio.run(Action::Play);
        peak(&studio.sound(RATE)[24_000..31_200])
    };
    let (breath, silence) = (in_the_pause(","), in_the_pause("."));
    assert!(breath > 0.003 && silence < 0.0001, "{breath} and {silence}");
}

#[test]
fn after_an_effect_that_changes_the_slot_each_note_sings_a_syllable_of_the_new_slot() {
    // A new VocalNoot: every slot is sung a syllable for each note.
    let mut studio = Studio::new();
    let singer = studio.add_wired("noot.vocal");
    studio.run(Action::AddPattern(singer));
    studio.run(Action::ShowTab(Tab::Pattern));
    for (param, value) in [(vocal::CONSONANTS, 0.0), (vocal::RELEASE, 20.0)] {
        studio.run(Action::SetParam { module: singer, param, value, done: true });
    }
    words(&mut studio, singer, 0, "Ooh ooh ooh ooh");
    words(&mut studio, singer, 1, "see see see see");
    for row in [0, 2, 4, 6] {
        note(&mut studio, 0, row, 0);
    }
    effect(&mut studio, 0, 4, "W02");
    assert_eq!(sung_column(&studio, 0), column(&[(0, "Ooh"), (2, "ooh"), (4, "see"), (6, "see")]));
    studio.settle();
    studio.run(Action::Play);
    let sound = studio.sound(8 * ROW);
    let heard = [0, 2, 4, 6].map(|row| {
        let note = &sound[row * ROW + ROW / 2..(row + 2) * ROW];
        if between(note, 2000, 3200) > 0.05 * between(note, 200, 1000) { "see" } else { "Ooh" }
    });
    assert_eq!(heard, ["Ooh", "Ooh", "see", "see"]);
}

#[test]
fn the_pattern_and_the_note_keys_sing_the_slot_that_the_effect_says() {
    // The first slot is a silent step. The second sings.
    let (mut studio, singer) = with_a_pattern();
    words(&mut studio, singer, 0, ".");
    words(&mut studio, singer, 1, "La");
    studio.run(Action::SetParam { module: singer, param: vocal::RELEASE, value: 20.0, done: true });
    note(&mut studio, 0, 0, 0);
    note(&mut studio, 0, 8, 0);
    effect(&mut studio, 0, 4, "W02");
    studio.settle();
    studio.run(Action::Play);
    let sound = studio.sound(12 * ROW);
    assert!(peak(&sound[..7 * ROW]) < 0.001 && peak(&sound[8 * ROW..]) > 0.05);
    studio.run(Action::Stop);
    studio.sound(RATE);

    for (row, sings) in [(3, false), (5, true)] {
        studio.run(Action::SetCursor { cursor: Cursor { row, track: 0, part: 0 }, select: false });
        studio.settle();
        studio.live.key(0, true);
        assert_eq!(peak(&studio.sound(4800)) > 0.05, sings, "with the cursor in row {row}");
        studio.live.key(0, false);
        studio.sound(RATE);
    }
}

// ---- The syllable that a note key sings

/// "Ooh see", a syllable for each note, with nothing but the vowels left of it.
fn ooh_see() -> (Studio, Id) {
    let (mut studio, singer) = with_words_by_note("Ooh see");
    for (param, value) in [(vocal::CONSONANTS, 0.0), (vocal::RELEASE, 20.0)] {
        studio.run(Action::SetParam { module: singer, param, value, done: true });
    }
    (studio, singer)
}

/// How much of a sound there is between two pitches, in Hz.
fn between(sound: &[f32], from: usize, to: usize) -> f32 {
    let level = |hz: usize| {
        let turn = |i: usize| std::f32::consts::TAU * (hz * i) as f32 / RATE as f32;
        let sum = |wave: fn(f32) -> f32| sound.iter().enumerate().map(|(i, x)| x * wave(turn(i))).sum::<f32>();
        sum(f32::sin).hypot(sum(f32::cos))
    };
    (from..to).step_by(20).map(level).sum()
}

/// Presses the Z key and lets it go. Which of the two syllables is heard: the mouth lets far
/// more through from 2000 to 3200 Hz in "ee" than in "oo".
fn syllable_heard(studio: &mut Studio) -> &'static str {
    studio.live.key(0, true);
    let sound = studio.sound(9600)[4800..].to_vec();
    studio.live.key(0, false);
    studio.sound(RATE / 4);
    assert!(peak(&sound) > 0.02);
    if between(&sound, 2000, 3200) > 0.05 * between(&sound, 200, 1000) { "see" } else { "Ooh" }
}

/// The same with the cursor in a row of the first track.
fn heard_in_row(studio: &mut Studio, row: u32) -> &'static str {
    studio.run(Action::SetCursor { cursor: Cursor { row, track: 0, part: 0 }, select: false });
    studio.settle();
    syllable_heard(studio)
}

#[test]
fn a_note_key_in_the_pattern_editor_sings_the_syllable_that_sung_shows_for_that_note() {
    let (mut studio, _) = ooh_see();
    for row in [0, 2, 4] {
        note(&mut studio, 0, row, 0);
    }
    assert_eq!(sung_column(&studio, 0), column(&[(0, "Ooh"), (2, "see"), (4, "Ooh")]));
    // In any order, and as often as it is pressed.
    for (row, sung) in [(2, "see"), (2, "see"), (0, "Ooh"), (4, "Ooh"), (2, "see")] {
        assert_eq!(heard_in_row(&mut studio, row), sung, "in row {row}");
    }

    // In a row with no note yet, it is the syllable that Sung shows once the note is there.
    assert_eq!(heard_in_row(&mut studio, 6), "see");
    note(&mut studio, 0, 6, 0);
    assert_eq!(sung_column(&studio, 0).last().unwrap(), &(6, "see".to_string()));
}

#[test]
fn a_breath_has_the_same_number_for_the_program_as_for_the_module() {
    // "Ooh" is syllable 1, the breath is 2 and "see" is 3.
    let (mut studio, singer) = ooh_see();
    words(&mut studio, singer, 0, "Ooh, see");
    for row in [0, 2, 4] {
        note(&mut studio, 0, row, 0);
    }
    assert_eq!(sung_column(&studio, 0), column(&[(0, "Ooh"), (2, "(breath)"), (4, "see")]));
    assert_eq!(heard_in_row(&mut studio, 4), "see");
    assert_eq!(heard_in_row(&mut studio, 0), "Ooh");
}

#[test]
fn a_note_key_follows_the_effects_that_change_the_syllable_of_a_row() {
    let (mut studio, _) = ooh_see();
    for row in [0, 2, 4, 6] {
        note(&mut studio, 0, row, 0);
    }
    // The first note goes to the second syllable, and the next slides and keeps it. W starts
    // the words again.
    effect(&mut studio, 0, 0, "Y02");
    effect(&mut studio, 0, 2, "G");
    effect(&mut studio, 0, 5, "W01");
    assert_eq!(sung_column(&studio, 0), column(&[(0, "see"), (4, "Ooh"), (6, "Ooh")]));
    for (row, sung) in [(0, "see"), (2, "see"), (4, "Ooh"), (6, "Ooh")] {
        assert_eq!(heard_in_row(&mut studio, row), sung, "in row {row}");
    }
}

#[test]
fn a_note_key_where_a_note_slides_takes_up_the_line_at_the_syllable_that_is_sung_there() {
    let (mut studio, singer) = ooh_see();
    studio.run(Action::SingByNote { module: singer, slot: 0, on: false });
    words(&mut studio, singer, 0, "Ooh[C4:4] see[C4:4]");
    for row in [0, 2, 4, 6] {
        note(&mut studio, 0, row, 0);
        if row > 0 {
            effect(&mut studio, 0, row, "G");
        }
    }
    assert_eq!(sung_column(&studio, 0), column(&[(0, "Ooh"), (4, "see")]));
    let heard = |studio: &mut Studio| [0, 2, 4, 6].map(|row| heard_in_row(studio, row));
    assert_eq!(heard(&mut studio), ["Ooh", "Ooh", "see", "see"]);

    // The line that slides is still the one it was, where another slot comes in on the way.
    words(&mut studio, singer, 1, "Ooh");
    effect(&mut studio, 0, 3, "W02");
    assert_eq!(heard(&mut studio), ["Ooh", "Ooh", "see", "see"]);
    // A note that does not slide starts the line.
    effect(&mut studio, 0, 4, "W01");
    assert_eq!(heard_in_row(&mut studio, 4), "Ooh");
}

#[test]
fn with_fixed_slots_a_key_where_a_note_slides_takes_up_the_line_whatever_slot_is_its_own() {
    let (mut studio, singer) = ooh_see();
    studio.run(Action::SetParam { module: singer, param: vocal::PLAYED, value: vocal::FIXED, done: true });
    // The note in the pattern sings the second slot. The key that is pressed has the first.
    words(&mut studio, singer, 0, "Ooh");
    words(&mut studio, singer, 1, "Ooh[C4:4] see[C4:4]");
    note(&mut studio, 0, 0, 1);
    note(&mut studio, 0, 4, 1);
    effect(&mut studio, 0, 4, "G");
    assert_eq!(sung_column(&studio, 0), column(&[(0, "Ooh"), (4, "see")]));
    assert_eq!((heard_in_row(&mut studio, 4), heard_in_row(&mut studio, 8)), ("see", "Ooh"));
}

#[test]
fn a_syllable_that_slides_is_kept_where_another_slot_comes_in_on_the_way() {
    let (mut studio, singer) = ooh_see();
    words(&mut studio, singer, 1, "Ooh");
    for row in [0, 2, 6] {
        note(&mut studio, 0, row, 0);
    }
    effect(&mut studio, 0, 4, "W02");
    effect(&mut studio, 0, 6, "G");
    assert_eq!(sung_column(&studio, 0), column(&[(0, "Ooh"), (2, "see")]));
    assert_eq!(heard_in_row(&mut studio, 6), "see");
}

#[test]
fn outside_the_pattern_editor_and_in_a_recording_the_note_keys_sing_the_syllables_in_turn() {
    let (mut studio, _) = ooh_see();
    studio.run(Action::ShowTab(Tab::Modules));
    studio.settle();
    assert_eq!([0; 3].map(|_| syllable_heard(&mut studio)), ["Ooh", "see", "Ooh"]);

    // A recording goes where the music is, and not to the row of the cursor.
    studio.run(Action::ShowTab(Tab::Pattern));
    let mut how = studio.app.settings().recording;
    how.count_in = false;
    studio.run(Action::SetNoteRecording(how));
    studio.run(Action::Record);
    studio.settle();
    assert_eq!([0; 3].map(|_| syllable_heard(&mut studio)), ["Ooh", "see", "Ooh"]);
}
