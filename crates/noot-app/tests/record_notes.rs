//! Recording notes: in pattern mode the record button plays the pattern in the editor round
//! and round, and writes what is played into the track at the cursor.

mod common;

use common::*;
use noot_app::{Action, Audio, AudioSettings, AudioState, Cursor, NoteRecording, Offline, Selected, Sound, Tab};
use noot_core::TICKS_PER_BEAT;
use noot_doc::{Id, Note};

/// The Z key is C-4, the note 60, and the X key the D above it.
const Z: u32 = 0;
const X: u32 = 2;
/// How long before a key goes down the sound it is played to was made: a block and a half of
/// the 256 frames the sound card asks for. A note is put that much earlier than it came.
const LATE: usize = 384;

/// A sine wired to the output with an empty pattern of 16 rows in the editor: two seconds
/// round. Notes are recorded with no count-in, unless a test asks for one.
fn ready() -> (Studio, Id) {
    ready_in(Studio::new())
}

fn ready_in(mut studio: Studio) -> (Studio, Id) {
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::AddPattern(sine));
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.run(Action::SetRows(16));
    set(&mut studio, |how| how.count_in = false);
    studio.settle();
    (studio, sine)
}

fn set(studio: &mut Studio, change: impl FnOnce(&mut NoteRecording)) {
    let mut how = studio.app.settings().recording;
    change(&mut how);
    studio.run(Action::SetNoteRecording(how));
}

/// Lets the pattern play on until it is this many frames from where it first started, and
/// the program write down what was played until then.
fn play_to(studio: &mut Studio, frame: usize) {
    let now = (studio.app.position() as f64 * BEAT as f64 / TICKS_PER_BEAT as f64).round() as usize;
    studio.sound(frame - now);
    studio.app.tick();
}

/// A key goes down or up when the pattern is this many frames from where it first started.
fn key_at(studio: &mut Studio, frame: usize, key: u32, down: bool) {
    play_to(studio, frame);
    studio.live.key(key, down);
}

/// Lets what was played reach the pattern: the audio thread hears the keys in its next
/// block, and the program writes them down when it next looks.
fn written(studio: &mut Studio) {
    studio.sound(256);
    studio.app.tick();
}

/// What a track holds: the row of each note with the note and its delay.
fn notes(studio: &Studio, track: usize) -> Vec<(u32, Note, Option<u8>)> {
    let cells = &studio.app.pattern().unwrap().tracks[track].cells;
    cells.iter().map(|(row, cell)| (*row, cell.note, cell.delay)).collect()
}

const C4: Note = Note::On(60);
const D4: Note = Note::On(62);

#[test]
fn record_starts_the_pattern_playing_and_a_note_goes_on_the_row_it_was_played_in() {
    let (mut studio, _) = ready();
    studio.keys(&["F10"]);
    assert!(studio.app.recording_notes() && studio.app.playing());

    // A third of the way into row 2, as it is heard.
    key_at(&mut studio, 2 * ROW + ROW / 3 + LATE, Z, true);
    written(&mut studio);
    assert_eq!(notes(&studio, 0), [(2, C4, Some(85))], "85 of 256 is a third of a row late");
    assert_eq!(studio.app.view.cursor, Cursor::default(), "the cursor stays where it is");
}

#[test]
fn what_is_played_to_a_group_goes_into_the_pattern_of_the_group() {
    let (mut studio, sine) = ready();
    let second = studio.add_wired("noot.sine");
    studio.run(Action::Select(Selected::Module(sine)));
    studio.run(Action::SelectAlso(second));
    studio.run(Action::GroupSelected);
    let Selected::Group(group) = studio.app.view.selected else { panic!("no group is selected") };
    studio.settle();
    assert_eq!(studio.app.pattern().unwrap().module, group, "the pattern of the sine is that of the group");
    studio.run(Action::Record);
    key_at(&mut studio, 2 * ROW + LATE, Z, true);
    written(&mut studio);
    assert_eq!(notes(&studio, 0), [(2, C4, None)]);
}

/// A sound card that asks for 1024 frames at a time, whatever it was set to.
struct BigBlocks(Offline);

impl Audio for BigBlocks {
    fn devices(&self) -> Vec<(String, String)> {
        self.0.devices()
    }

    fn inputs(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    fn start(&mut self, settings: &AudioSettings, sound: Sound) -> Result<(), String> {
        self.0.start(settings, sound)
    }

    fn state(&self) -> AudioState {
        AudioState { block: 1024, ..self.0.state() }
    }
}

#[test]
fn a_sound_card_that_asks_for_bigger_blocks_than_it_was_set_to_is_allowed_for() {
    let folder = Studio::new().folder;
    let (mut studio, _) = ready_in(Studio::with_sound_card(folder, |offline| Box::new(BigBlocks(offline))));
    assert_eq!(studio.app.settings().audio.frames, 256, "the block size that was asked for");
    studio.run(Action::Record);
    // A block and a half of 1024 frames after row 4 was heard.
    key_at(&mut studio, 4 * ROW + 1536, Z, true);
    written(&mut studio);
    assert_eq!(notes(&studio, 0), [(4, C4, None)]);
}

#[test]
fn letting_go_of_the_key_writes_a_note_off() {
    let (mut studio, _) = ready();
    studio.run(Action::Record);
    key_at(&mut studio, 2 * ROW + LATE, Z, true);
    key_at(&mut studio, 5 * ROW + ROW / 2 + LATE, Z, false);
    written(&mut studio);
    assert_eq!(notes(&studio, 0), [(2, C4, None), (5, Note::Off, Some(128))]);

    // A key let go in the row its note is on ends the note on the row after.
    key_at(&mut studio, 8 * ROW + LATE, X, true);
    key_at(&mut studio, 8 * ROW + ROW / 2 + LATE, X, false);
    written(&mut studio);
    assert_eq!(notes(&studio, 0)[2..], [(8, D4, None), (9, Note::Off, None)]);
}

#[test]
fn a_note_played_a_little_before_a_row_goes_on_that_row() {
    let (mut studio, _) = ready();
    studio.run(Action::Record);
    // 15 ms early: inside the window of 20 ms.
    key_at(&mut studio, 4 * ROW - 720 + LATE, Z, true);
    key_at(&mut studio, 5 * ROW + LATE, Z, false);
    // 40 ms early is not: that is where it was played.
    key_at(&mut studio, 8 * ROW - 1920 + LATE, X, true);
    written(&mut studio);
    assert_eq!(notes(&studio, 0), [(4, C4, None), (5, Note::Off, None), (7, D4, Some(174))]);
}

#[test]
fn the_window_for_early_notes_can_be_made_wider_or_done_without() {
    let (mut studio, _) = ready();
    set(&mut studio, |how| how.snap_ms = 0);
    studio.run(Action::Record);
    key_at(&mut studio, 4 * ROW - 720 + LATE, Z, true);
    written(&mut studio);
    assert_eq!(notes(&studio, 0), [(3, C4, Some(225))], "15 ms before row 4, and written so");

    let (mut studio, _) = ready();
    set(&mut studio, |how| how.snap_ms = 50);
    studio.run(Action::Record);
    key_at(&mut studio, 8 * ROW - 1920 + LATE, Z, true);
    play_to(&mut studio, 8 * ROW);
    written(&mut studio);
    assert_eq!(notes(&studio, 0), [(8, C4, None)], "40 ms early is inside a window of 50");
}

#[test]
fn every_note_can_be_put_on_the_row_nearest_to_it() {
    let (mut studio, _) = ready();
    set(&mut studio, |how| how.to_rows = true);
    studio.run(Action::Record);
    key_at(&mut studio, 2 * ROW + ROW * 2 / 5 + LATE, Z, true);
    key_at(&mut studio, 4 * ROW + ROW * 3 / 5 + LATE, Z, false);
    key_at(&mut studio, 8 * ROW + ROW * 3 / 5 + LATE, X, true);
    play_to(&mut studio, 10 * ROW);
    assert_eq!(notes(&studio, 0), [(2, C4, None), (5, Note::Off, None), (9, D4, None)]);
}

#[test]
fn a_chord_goes_across_the_tracks_from_the_one_the_cursor_is_in() {
    let (mut studio, _) = ready();
    studio.run(Action::SetCursor { cursor: Cursor { row: 0, track: 2, part: 0 }, select: false });
    studio.run(Action::Record);
    play_to(&mut studio, 4 * ROW + LATE);
    [0, 4, 7].into_iter().for_each(|key| studio.live.key(key, true));
    written(&mut studio);
    let chord: Vec<Note> = (2..5).map(|track| studio.cell(track, 4).note).collect();
    assert_eq!(chord, [Note::On(60), Note::On(64), Note::On(67)]);
    assert_eq!(studio.app.pattern().unwrap().tracks.len(), 5, "the pattern had four tracks: one was added");
    assert!(notes(&studio, 0).is_empty() && notes(&studio, 1).is_empty());

    // Once a key is let go its track is free for the next note.
    key_at(&mut studio, 6 * ROW + LATE, 4, false);
    key_at(&mut studio, 8 * ROW + LATE, X, true);
    written(&mut studio);
    assert_eq!(notes(&studio, 3), [(4, Note::On(64), None), (6, Note::Off, None), (8, D4, None)]);
}

#[test]
fn how_hard_a_key_of_a_midi_keyboard_was_hit_goes_in_the_volume_column() {
    let (mut studio, _) = ready();
    studio.run(Action::Record);
    play_to(&mut studio, 4 * ROW + LATE);
    studio.live.midi(72, 64, true, 0);
    written(&mut studio);
    let cell = studio.cell(0, 4);
    assert_eq!((cell.note, cell.volume), (Note::On(72), Some(64)));

    // A key of the computer is always at full level, and has no volume written.
    play_to(&mut studio, 6 * ROW + LATE);
    studio.live.midi(72, 0, false, 0);
    key_at(&mut studio, 8 * ROW + LATE, Z, true);
    written(&mut studio);
    let cell = studio.cell(0, 8);
    assert_eq!((cell.note, cell.volume), (C4, None));
}

#[test]
fn each_time_round_adds_to_what_is_there_and_all_of_a_recording_is_one_step() {
    let (mut studio, _) = ready();
    studio.run(Action::EnterNote(11));
    let typed = (0, Note::On(71), None);
    studio.run(Action::Record);
    key_at(&mut studio, 4 * ROW + LATE, Z, true);
    key_at(&mut studio, 5 * ROW + LATE, Z, false);
    // The second time round: the pattern is 16 rows long.
    key_at(&mut studio, (16 + 8) * ROW + LATE, X, true);
    key_at(&mut studio, (16 + 9) * ROW + LATE, X, false);
    written(&mut studio);
    let recorded = [typed, (4, C4, None), (5, Note::Off, None), (8, D4, None), (9, Note::Off, None)];
    assert_eq!(notes(&studio, 0), recorded);

    studio.keys(&["Space"]);
    assert!(!studio.app.recording_notes() && !studio.app.playing());
    assert_eq!(studio.app.undo_label(), Some("Record notes"));
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(notes(&studio, 0), [typed], "one undo takes out all that was recorded");
}

#[test]
fn with_replace_the_first_note_of_a_time_round_takes_out_what_was_there() {
    let (mut studio, _) = ready();
    set(&mut studio, |how| how.replace = true);
    studio.run(Action::EnterNote(11));
    studio.run(Action::SetCursor { cursor: Cursor { row: 0, track: 1, part: 0 }, select: false });
    studio.run(Action::EnterNote(11));
    studio.run(Action::Record);
    key_at(&mut studio, 4 * ROW + LATE, Z, true);
    key_at(&mut studio, 5 * ROW + LATE, Z, false);
    written(&mut studio);
    assert_eq!(notes(&studio, 1), [(4, C4, None), (5, Note::Off, None)], "what was typed there has gone");
    assert_eq!(notes(&studio, 0).len(), 1, "the track before the cursor is not recorded into");

    // Nothing is played the second time round, so nothing goes. The third time round a note is.
    key_at(&mut studio, (32 + 8) * ROW + LATE, X, true);
    written(&mut studio);
    assert_eq!(notes(&studio, 1), [(8, D4, None)]);
}

#[test]
fn a_recorded_note_is_heard_once_as_it_is_played_and_again_the_next_time_round() {
    let (mut studio, _) = ready();
    studio.run(Action::Record);
    // 15 ms before row 4: it is written on row 4, which the pattern has yet to reach.
    key_at(&mut studio, 4 * ROW - 720 + LATE, Z, true);
    key_at(&mut studio, 5 * ROW + LATE, Z, false);
    play_to(&mut studio, 8 * ROW);
    assert_eq!(notes(&studio, 0), [(4, C4, None), (5, Note::Off, None)]);
    assert!(peak(&studio.sound(4 * ROW)) < 0.05, "the note is dying away: it was not played a second time");

    play_to(&mut studio, (16 + 4) * ROW);
    assert!(peak(&studio.sound(ROW / 2)) > 0.2, "the pattern plays it the next time round");
}

#[test]
fn a_bar_is_counted_in_before_the_pattern_starts() {
    let (mut studio, _) = ready();
    set(&mut studio, |how| how.count_in = true);
    // A note on the second beat of the pattern, which rings on.
    studio.run(Action::SetCursor { cursor: Cursor { row: 4, track: 0, part: 0 }, select: false });
    studio.run(Action::EnterNote(Z));
    assert!(!studio.app.metronome(), "the metronome is off, and the count sounds all the same");
    studio.run(Action::Record);

    let mut count = studio.sound(BEAT);
    assert!(studio.app.position() < 0, "the pattern starts a bar from now");
    let row = noot_app::play_row(studio.app.pattern().unwrap(), studio.app.position());
    assert_eq!(row, 0, "until then it is shown waiting on its first row");
    count.extend(studio.sound(3 * BEAT));
    for beat in 0..4 {
        assert!(peak(&count[beat * BEAT..][..2000]) > 0.1, "a tone on beat {} of the count", beat + 1);
    }
    assert!(peak(&count[BEAT + 4000..2 * BEAT]) < 0.001, "between the tones nothing of the pattern plays");

    let bar = studio.sound(2 * BEAT);
    assert!(peak(&bar[..BEAT]) < 0.001, "the count is over: no tone on the first beat of the pattern");
    assert!(peak(&bar[BEAT..]) > 0.2, "and the pattern plays its note");
}

#[test]
fn what_is_played_in_the_count_is_not_kept_but_for_a_note_just_before_the_pattern_starts() {
    let (mut studio, _) = ready();
    set(&mut studio, |how| how.count_in = true);
    studio.run(Action::Record);
    studio.sound(BEAT);
    studio.live.key(Z, true);
    studio.sound(BEAT);
    studio.live.key(Z, false);
    // 10 ms before the pattern starts: this note is meant for its first row.
    studio.sound(2 * BEAT - 480 + LATE);
    studio.live.key(X, true);
    studio.sound(BEAT);
    studio.app.tick();
    assert_eq!(notes(&studio, 0), [(0, D4, None)]);
}

#[test]
fn record_again_ends_the_recording_and_the_pattern_plays_on() {
    let (mut studio, _) = ready();
    studio.run(Action::Record);
    key_at(&mut studio, 4 * ROW + LATE, Z, true);
    written(&mut studio);
    studio.keys(&["F10"]);
    assert!(!studio.app.recording_notes() && studio.app.playing());
    assert_eq!(studio.app.status, "Recording is over");

    key_at(&mut studio, 8 * ROW + LATE, X, true);
    written(&mut studio);
    assert_eq!(notes(&studio, 0), [(4, C4, None)], "what is played now is not written");
}

#[test]
fn patterns_that_are_playing_are_recorded_into_from_where_they_are() {
    let (mut studio, _) = ready();
    set(&mut studio, |how| how.count_in = true);
    studio.run(Action::Play);
    studio.sound(3 * ROW);
    studio.run(Action::Record);
    assert!(studio.app.position() > 0, "no count-in: the pattern was not started again");
    key_at(&mut studio, 4 * ROW + LATE, Z, true);
    written(&mut studio);
    assert_eq!(notes(&studio, 0), [(4, C4, None)]);
}

#[test]
fn while_notes_are_recorded_the_note_keys_sound_wherever_the_cursor_is() {
    let (mut studio, _) = ready();
    const VOLUME: usize = 1;
    studio.run(Action::SetCursor { cursor: Cursor { row: 0, track: 0, part: VOLUME }, select: false });
    studio.live.key(Z, true);
    assert!(peak(&studio.sound(4800)) < 0.001, "a number is typed there, so the key is silent");
    studio.live.key(Z, false);

    studio.run(Action::Record);
    key_at(&mut studio, 4 * ROW + LATE, Z, true);
    assert!(peak(&studio.sound(4800)) > 0.2);
    studio.app.tick();
    assert_eq!(notes(&studio, 0), [(4, C4, None)]);
}

#[test]
fn recording_ends_when_another_pattern_is_put_in_the_editor() {
    let (mut studio, sine) = ready();
    let first = studio.app.pattern().unwrap().id;
    studio.run(Action::Record);
    studio.run(Action::AddPattern(sine));
    assert!(!studio.app.recording_notes());
    studio.run(Action::SelectPattern(first));
    key_at(&mut studio, 4 * ROW + LATE, Z, true);
    written(&mut studio);
    assert!(notes(&studio, 0).is_empty());
}

#[test]
fn notes_are_recorded_into_a_track_of_notes_of_a_pattern() {
    let mut studio = Studio::new();
    studio.run(Action::Record);
    assert_eq!(studio.app.status, "To record notes, open a pattern and put the cursor in the track they are to go in");
    assert!(!studio.app.recording_notes() && !studio.app.playing());

    // The cursor is in a parameter column.
    let (mut studio, sine) = ready();
    studio.run(Action::AddParamColumn { module: sine, param: 0 });
    let column = studio.app.pattern().unwrap().tracks.len();
    studio.run(Action::SetCursor { cursor: Cursor { row: 0, track: column, part: 1 }, select: false });
    studio.run(Action::Record);
    assert!(!studio.app.recording_notes());
}

#[test]
fn in_song_mode_the_record_button_starts_the_song_and_records_into_it_and_not_into_the_pattern() {
    let (mut studio, _) = ready();
    studio.run(Action::SetSongMode(true));
    studio.run(Action::Record);
    assert!(studio.app.view.record && !studio.app.recording_notes() && studio.app.playing());
    assert_eq!(
        studio.app.status,
        "Recording into the song: the knobs you turn, the notes you play and the moves of controllers. Record \
         again, or stop, ends it"
    );
    studio.run(Action::Record);
    assert!(!studio.app.view.record);
}

#[test]
fn what_is_recorded_into_a_variation_is_its_own() {
    let (mut studio, _) = ready();
    let original = studio.app.pattern().unwrap().id;
    studio.run(Action::AddVariationHere);
    studio.run(Action::Record);
    key_at(&mut studio, 4 * ROW + LATE, Z, true);
    written(&mut studio);
    assert_eq!(notes(&studio, 0), [(4, C4, None)]);
    let of_original = &studio.app.doc().pattern(original).unwrap().tracks[0].cells;
    assert!(of_original.is_empty(), "the original has no such note");
}

#[test]
fn the_notes_of_another_module_are_not_written_into_the_pattern() {
    let (mut studio, _) = ready();
    let other = studio.add_wired("noot.sine");
    studio.run(Action::ShowTab(Tab::Modules));
    studio.run(Action::Select(Selected::Module(other)));
    studio.run(Action::Record);
    assert!(studio.app.recording_notes());
    key_at(&mut studio, 4 * ROW + LATE, Z, true);
    written(&mut studio);
    assert!(notes(&studio, 0).is_empty(), "the keys play the module that is selected on the floor");
}

#[test]
fn how_notes_are_recorded_is_kept_from_one_session_to_the_next() {
    let as_it_comes = NoteRecording { count_in: true, snap_ms: 20, to_rows: false, replace: false, takes: false };
    let mut studio = Studio::new();
    assert_eq!(studio.app.settings().recording, as_it_comes);

    let how = NoteRecording { count_in: false, snap_ms: 50, to_rows: true, replace: true, takes: false };
    studio.run(Action::SetNoteRecording(how));
    let next = Studio::in_folder(studio.folder.clone());
    assert_eq!(next.app.settings().recording, how);
}

#[test]
fn each_time_round_can_be_a_take_of_its_own_and_the_last_is_heard_afterwards() {
    let (mut studio, sine) = ready();
    set(&mut studio, |how| how.takes = true);
    let original = studio.app.view.pattern.unwrap();
    studio.keys(&["F10"]);
    // The 16 rows of the pattern are four beats.
    let round = 4 * BEAT;
    key_at(&mut studio, BEAT + LATE, Z, true);
    key_at(&mut studio, 2 * BEAT + LATE, Z, false);
    // Nothing is played in the second time round, so it is no take.
    key_at(&mut studio, 2 * round + LATE, X, true);
    key_at(&mut studio, 2 * round + BEAT + LATE, X, false);
    written(&mut studio);
    studio.keys(&["F10"]);

    let doc = studio.app.doc();
    let names: Vec<&str> = doc.patterns.iter().map(|pattern| pattern.name.as_str()).collect();
    let name = &doc.pattern(original).unwrap().name;
    assert_eq!(names, [name.clone(), format!("{name} take 1"), format!("{name} take 2")]);
    assert!(doc.pattern(original).unwrap().tracks.iter().all(|track| track.cells.is_empty()));
    let cells = |pattern: usize| {
        let cells = &doc.patterns[pattern].tracks[0].cells;
        cells.iter().map(|(row, cell)| (*row, cell.note)).collect::<Vec<_>>()
    };
    assert_eq!(cells(1), [(4, C4), (8, Note::Off)]);
    assert_eq!(cells(2), [(0, D4), (4, Note::Off)]);
    assert_eq!(studio.app.view.pattern, Some(doc.patterns[2].id));
    assert_eq!(doc.looped(sine), Some(doc.patterns[2].id));
    assert_eq!(studio.app.status, "Recording is over: 2 takes, each in the list of patterns");
    // All of it is one step.
    studio.run(Action::Undo);
    assert_eq!(studio.app.doc().patterns.len(), 1);
}
