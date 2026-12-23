//! Arranging the song: blocks, the loop, markers, tempo, and time itself.

mod common;

use common::*;
use noot_app::{Action, Selected, Snap, Tab, display_that_fits};
use noot_core::TICKS_PER_BEAT as BEATS;
use noot_doc::{BlockDisplay, ChangeTo, Id};

/// A sine wired to the output, with a 16 beat pattern that holds one note at its top.
/// Returns (studio, sine, pattern).
fn sine_with_a_pattern() -> (Studio, Id, Id) {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::AddPattern(sine));
    studio.run(Action::EnterNote(0));
    let pattern = studio.app.pattern().unwrap().id;
    studio.run(Action::ShowTab(Tab::Song));
    (studio, sine, pattern)
}

/// Puts a block of the pattern at a beat of the song and returns it.
fn block_at(studio: &mut Studio, pattern: Id, beat: i64) -> Id {
    studio.run(Action::AddBlock { pattern, start: beat * BEATS });
    match studio.app.view.selected {
        Selected::Block(id) => id,
        _ => panic!("no block was added: {}", studio.app.status),
    }
}

/// The blocks of the first lane as (start, length, offset into the pattern), in beats.
fn blocks(studio: &Studio) -> Vec<(i64, i64, i64)> {
    let lane = &studio.app.doc().lanes[0];
    lane.blocks.iter().map(|b| (b.start / BEATS, b.length / BEATS, b.offset / BEATS)).collect()
}

#[test]
fn a_new_block_is_as_long_as_its_pattern_and_is_left_selected() {
    let (mut studio, _, pattern) = sine_with_a_pattern();
    let block = block_at(&mut studio, pattern, 4);
    assert_eq!(blocks(&studio), [(4, 16, 0)]);
    assert_eq!(studio.app.view.selected, Selected::Block(block));
    assert_eq!(studio.app.undo_label(), Some("Add a block of Pattern 1"));
}

#[test]
fn a_block_for_a_module_plays_its_pattern_and_a_module_with_none_gets_one() {
    let (mut studio, sine, _) = sine_with_a_pattern();
    studio.run(Action::AddBlockOn { module: sine, start: 0 });
    assert_eq!(studio.app.doc().patterns.len(), 1, "the sine has a pattern already");

    let synth = studio.add_wired("noot.synth");
    studio.run(Action::AddBlockOn { module: synth, start: 0 });
    let made = studio.app.doc().patterns.iter().find(|p| p.module == synth).expect("the synth got a pattern");
    assert_eq!(studio.app.doc().lanes[1].blocks[0].pattern, made.id);
    studio.run(Action::Undo);
    assert!(studio.app.doc().patterns.iter().all(|p| p.module != synth), "the pattern and the block are one step");
}

#[test]
fn the_song_tab_plays_the_song_and_the_pattern_tab_plays_the_pattern() {
    let (mut studio, _, pattern) = sine_with_a_pattern();
    block_at(&mut studio, pattern, 2);
    studio.settle();

    assert!(studio.app.view.song_mode, "showing the song makes play mean the song");
    studio.keys(&["Space"]);
    assert_eq!(peak(&studio.sound(BEAT)), 0.0, "the block starts on beat 2");
    studio.sound(BEAT);
    assert!(peak(&studio.sound(BEAT)) > 0.3);
    studio.keys(&["Space"]);

    studio.run(Action::ShowTab(Tab::Pattern));
    studio.settle();
    studio.keys(&["Space"]);
    assert!(peak(&studio.sound(BEAT)) > 0.3, "the pattern plays from its top");
}

#[test]
fn play_stops_by_itself_when_the_song_has_been_played() {
    let (mut studio, _, pattern) = sine_with_a_pattern();
    let block = block_at(&mut studio, pattern, 0);
    studio.run(Action::ResizeBlock { id: block, length: 2 * BEATS, done: true });
    studio.settle();
    studio.keys(&["Space"]);
    studio.sound(BEAT);
    assert!(studio.app.playing());
    studio.sound(2 * BEAT);
    studio.app.tick();
    assert!(!studio.app.playing(), "the play button is up again");
    assert!(peak(&studio.sound(BEAT)[BEAT / 2..]) < 0.01, "and the note was let go");
}

#[test]
fn play_from_the_cursor_starts_the_song_where_the_cursor_is() {
    let (mut studio, _, pattern) = sine_with_a_pattern();
    block_at(&mut studio, pattern, 0);
    studio.settle();
    studio.run(Action::SetSongCursor(8 * BEATS));
    studio.keys(&["Shift+Space"]);
    studio.sound(BEAT);
    let beats_in = studio.app.position() as f64 / BEATS as f64;
    assert!((beats_in - 9.0).abs() < 0.01, "a beat after beat 8: {beats_in}");
}

#[test]
fn a_block_is_moved_made_longer_and_trimmed_and_each_drag_is_one_step_to_undo() {
    let (mut studio, _, pattern) = sine_with_a_pattern();
    let block = block_at(&mut studio, pattern, 0);

    for (beat, done) in [(1, false), (2, false), (4, true)] {
        studio.run(Action::MoveBlock { id: block, start: beat * BEATS, done });
    }
    assert_eq!(blocks(&studio), [(4, 16, 0)]);

    studio.run(Action::ResizeBlock { id: block, length: 40 * BEATS, done: true });
    assert_eq!(blocks(&studio), [(4, 40, 0)], "two and a half times round the pattern");

    for (beat, done) in [(5, false), (22, true)] {
        studio.run(Action::TrimBlock { id: block, start: beat * BEATS, done });
    }
    assert_eq!(blocks(&studio), [(22, 22, 18)], "the end stays, and it starts 2 beats into the pattern's second time");

    studio.keys(&["Ctrl+Z"]);
    assert_eq!(blocks(&studio), [(4, 40, 0)], "the whole trim");
    studio.keys(&["Ctrl+Z", "Ctrl+Z"]);
    assert_eq!(blocks(&studio), [(0, 16, 0)], "and the whole move");
}

#[test]
fn a_block_whose_start_is_trimmed_goes_on_counting_the_times_round_as_one_that_is_cut_does() {
    // A pattern of 16 beats in a block of 40, which is cut or trimmed 20 beats in: 4 beats
    // into its second time round.
    let long_block = || {
        let (mut studio, _, pattern) = sine_with_a_pattern();
        let block = block_at(&mut studio, pattern, 0);
        studio.run(Action::ResizeBlock { id: block, length: 40 * BEATS, done: true });
        (studio, block)
    };
    // Time that is put into the song cuts the block in two there.
    let (mut cut, _) = long_block();
    cut.run(Action::InsertTime { at: 20 * BEATS, length: 4 * BEATS });
    assert_eq!(blocks(&cut), [(0, 20, 0), (24, 20, 20)]);

    let (mut trimmed, block) = long_block();
    trimmed.run(Action::TrimBlock { id: block, start: 20 * BEATS, done: true });
    assert_eq!(blocks(&trimmed), [(20, 20, 20)], "the same 20 beats in as the second half of the cut");
}

#[test]
fn a_start_that_is_dragged_before_the_first_time_round_and_back_leaves_the_block_as_it_was() {
    let (mut studio, _, pattern) = sine_with_a_pattern();
    let block = block_at(&mut studio, pattern, 8);
    assert_eq!(blocks(&studio), [(8, 16, 0)]);
    // Before the first time round of a pattern comes the end of the pattern.
    studio.run(Action::TrimBlock { id: block, start: 6 * BEATS, done: false });
    assert_eq!(blocks(&studio), [(6, 18, 14)]);
    studio.run(Action::TrimBlock { id: block, start: 8 * BEATS, done: true });
    assert_eq!(blocks(&studio), [(8, 16, 0)], "not a block that starts at its second time round");
}

#[test]
fn a_block_cannot_be_put_where_another_is() {
    let (mut studio, _, pattern) = sine_with_a_pattern();
    let first = block_at(&mut studio, pattern, 0);
    block_at(&mut studio, pattern, 16);

    studio.run(Action::MoveBlock { id: first, start: 8 * BEATS, done: true });
    assert_eq!(studio.app.status, "there is another block in the way");
    assert_eq!(blocks(&studio), [(0, 16, 0), (16, 16, 0)]);
    studio.run(Action::AddBlock { pattern, start: 20 * BEATS });
    assert_eq!(blocks(&studio).len(), 2);
}

#[test]
fn a_duplicate_is_a_linked_copy_until_it_is_made_unique() {
    let (mut studio, _, pattern) = sine_with_a_pattern();
    block_at(&mut studio, pattern, 0);
    studio.keys(&["Ctrl+D"]);
    assert_eq!(blocks(&studio), [(0, 16, 0), (16, 16, 0)], "straight after the block it was made from");
    let plays = |studio: &Studio| studio.app.doc().lanes[0].blocks.iter().map(|b| b.pattern).collect::<Vec<_>>();
    assert_eq!(plays(&studio), [pattern, pattern], "both play the one pattern");

    studio.keys(&["Ctrl+U"]);
    let own = plays(&studio)[1];
    assert_ne!(own, pattern);
    assert_eq!(studio.app.doc().pattern(own).unwrap().name, "Pattern 1 2");
    assert_eq!(studio.app.status, "This block now plays Pattern 1 2, a pattern of its own");
    assert_eq!(studio.app.doc().pattern(own).unwrap().tracks, studio.app.doc().pattern(pattern).unwrap().tracks);
}

#[test]
fn a_block_can_be_given_another_pattern_of_its_module_but_not_of_another() {
    let (mut studio, sine, pattern) = sine_with_a_pattern();
    let block = block_at(&mut studio, pattern, 0);
    studio.run(Action::AddPattern(sine));
    let second = studio.app.pattern().unwrap().id;
    studio.run(Action::SetBlockPattern { id: block, pattern: second });
    assert_eq!(studio.app.doc().lanes[0].blocks[0].pattern, second);

    let synth = studio.add("noot.synth");
    studio.run(Action::AddPattern(synth));
    let foreign = studio.app.pattern().unwrap().id;
    studio.run(Action::SetBlockPattern { id: block, pattern: foreign });
    assert_eq!(studio.app.status, "a block plays a pattern of its own module");
    assert_eq!(studio.app.doc().lanes[0].blocks[0].pattern, second);
}

#[test]
fn delete_takes_the_selected_block_out_of_the_song() {
    let (mut studio, _, pattern) = sine_with_a_pattern();
    block_at(&mut studio, pattern, 0);
    block_at(&mut studio, pattern, 16);
    studio.keys(&["Delete"]);
    assert_eq!(blocks(&studio), [(0, 16, 0)]);
    assert_eq!(studio.app.view.selected, Selected::Nothing);
    assert_eq!(studio.app.doc().patterns.len(), 1, "the pattern is still there");
}

#[test]
fn the_loop_key_loops_the_selected_block_and_takes_the_loop_off_again() {
    let (mut studio, _, pattern) = sine_with_a_pattern();
    block_at(&mut studio, pattern, 16);
    studio.keys(&["Ctrl+L"]);
    assert_eq!(studio.app.doc().loop_region, Some((16 * BEATS, 32 * BEATS)));
    studio.keys(&["Ctrl+L"]);
    assert_eq!(studio.app.doc().loop_region, None);

    // With nothing selected, it is the bar the cursor is in.
    studio.run(Action::Select(Selected::Nothing));
    studio.run(Action::SetSongCursor(9 * BEATS));
    studio.keys(&["Ctrl+L"]);
    assert_eq!(studio.app.doc().loop_region, Some((8 * BEATS, 12 * BEATS)));
}

#[test]
fn the_cursor_and_the_pointer_go_to_bars_or_beats_as_snap_is_set() {
    let (mut studio, ..) = sine_with_a_pattern();
    let near_beat_six = 6 * BEATS + BEATS / 3;
    assert_eq!(studio.app.snap(near_beat_six), 8 * BEATS, "the nearest bar");
    studio.run(Action::SetSnap(Snap::Beat));
    assert_eq!(studio.app.snap(near_beat_six), 6 * BEATS);
    studio.run(Action::SetSnap(Snap::Off));
    assert_eq!(studio.app.snap(near_beat_six), near_beat_six);

    studio.run(Action::SetSnap(Snap::Bar));
    studio.keys(&["Right", "Right", "Right", "Left"]);
    assert_eq!(studio.app.view.song_cursor, 8 * BEATS, "three bars on and one back");
    studio.keys(&["Home", "Left"]);
    assert_eq!(studio.app.view.song_cursor, 0, "not before the start");
}

/// A song of three 16 beat blocks, with a marker at the start of each: Intro, Verse, Chorus.
fn three_sections() -> (Studio, [Id; 3]) {
    let (mut studio, _, pattern) = sine_with_a_pattern();
    let mut markers = [0; 3];
    for (n, name) in ["Intro", "Verse", "Chorus"].into_iter().enumerate() {
        block_at(&mut studio, pattern, 16 * n as i64);
        studio.run(Action::AddMarker { tick: 16 * n as i64 * BEATS, name: name.into() });
        let Selected::Marker(id) = studio.app.view.selected else { panic!("no marker was added") };
        markers[n] = id;
    }
    (studio, markers)
}

fn markers(studio: &Studio) -> Vec<(i64, &str)> {
    studio.app.doc().markers.iter().map(|m| (m.tick / BEATS, m.name.as_str())).collect()
}

#[test]
fn a_marker_goes_in_at_the_cursor_and_the_cursor_jumps_from_marker_to_marker() {
    let (mut studio, _) = three_sections();
    studio.run(Action::SetSongCursor(40 * BEATS));
    studio.keys(&["Ctrl+M"]);
    assert_eq!(markers(&studio), [(0, "Intro"), (16, "Verse"), (32, "Chorus"), (40, "Part 4")]);

    studio.keys(&["Home", "Ctrl+Right", "Ctrl+Right"]);
    assert_eq!(studio.app.view.song_cursor, 32 * BEATS);
    studio.keys(&["Ctrl+Left"]);
    assert_eq!(studio.app.view.song_cursor, 16 * BEATS);
    studio.keys(&["End", "Ctrl+Right"]);
    assert_eq!(studio.app.view.song_cursor, 48 * BEATS, "after the last marker there is the end of the song");
}

#[test]
fn a_section_runs_from_its_marker_to_the_next_and_can_be_moved_with_what_is_in_it() {
    let (mut studio, [intro, verse, chorus]) = three_sections();
    assert_eq!(studio.app.section(verse), Some((16 * BEATS, 32 * BEATS)));
    assert_eq!(studio.app.section(chorus), Some((32 * BEATS, 48 * BEATS)), "the last one runs to the end of the song");

    // The chorus goes to the very start.
    let (from, to) = studio.app.section(chorus).unwrap();
    studio.run(Action::MoveTime { from, to, at: 0 });
    assert_eq!(markers(&studio), [(0, "Chorus"), (16, "Intro"), (32, "Verse")]);
    assert_eq!(blocks(&studio), [(0, 16, 0), (16, 16, 0), (32, 16, 0)]);
    assert_eq!(studio.app.undo_label(), Some("Move part of the song"));

    let (from, to) = studio.app.section(intro).unwrap();
    studio.run(Action::MoveTime { from, to, at: from + 4 * BEATS });
    assert_eq!(studio.app.status, "a part of the song cannot be moved into itself");
}

#[test]
fn time_can_be_put_in_copied_and_taken_out_on_every_lane_at_once() {
    let (mut studio, _) = three_sections();
    studio.run(Action::InsertTime { at: 16 * BEATS, length: 4 * BEATS });
    assert_eq!(blocks(&studio), [(0, 16, 0), (20, 16, 0), (36, 16, 0)]);
    assert_eq!(markers(&studio), [(0, "Intro"), (20, "Verse"), (36, "Chorus")]);

    studio.run(Action::RemoveTime { from: 16 * BEATS, to: 36 * BEATS });
    assert_eq!(blocks(&studio), [(0, 16, 0), (16, 16, 0)]);
    assert_eq!(markers(&studio), [(0, "Intro"), (16, "Chorus")]);

    studio.run(Action::CopyTime { from: 0, to: 16 * BEATS, at: 32 * BEATS });
    assert_eq!(markers(&studio), [(0, "Intro"), (16, "Chorus"), (32, "Intro")]);
    assert_eq!(blocks(&studio).len(), 3);
}

#[test]
fn the_tempo_can_change_along_the_song_and_a_change_at_the_start_is_the_songs_own_tempo() {
    let (mut studio, _, pattern) = sine_with_a_pattern();
    block_at(&mut studio, pattern, 0);
    studio.run(Action::AddChange { tick: 0, to: ChangeTo::Tempo(100.0) });
    assert_eq!((studio.app.doc().tempo, studio.app.doc().changes.len()), (100.0, 0));

    studio.run(Action::AddChange { tick: 8 * BEATS, to: ChangeTo::Tempo(150.0) });
    let Selected::Change(change) = studio.app.view.selected else { panic!("the new change is selected") };
    for (tempo, done) in [(151.0, false), (160.0, false), (900.0, true)] {
        studio.run(Action::SetChange { id: change, to: ChangeTo::Tempo(tempo), done });
    }
    assert_eq!(studio.app.doc().tempo_at(8 * BEATS), 400.0, "no faster than the fastest tempo");
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(studio.app.doc().tempo_at(8 * BEATS), 150.0, "the whole drag is one step");

    studio.keys(&["Delete"]);
    assert_eq!(studio.app.doc().tempo_at(8 * BEATS), 100.0);
}

#[test]
fn deleting_a_pattern_or_its_module_takes_its_blocks_and_nothing_is_left_selected() {
    let (mut studio, sine, pattern) = sine_with_a_pattern();
    block_at(&mut studio, pattern, 0);
    studio.run(Action::DeletePattern(pattern));
    assert!(studio.app.doc().lanes[0].blocks.is_empty());
    assert_eq!(studio.app.view.selected, Selected::Nothing);

    studio.keys(&["Ctrl+Z"]);
    assert_eq!(blocks(&studio), [(0, 16, 0)]);
    studio.run(Action::Select(Selected::Module(sine)));
    studio.run(Action::DeleteSelected);
    assert!(studio.app.doc().lanes.is_empty());
}

#[test]
fn blocks_are_drawn_as_the_project_says_unless_a_lane_has_a_choice_of_its_own() {
    let (mut studio, sine, _) = sine_with_a_pattern();
    let drums = studio.add_wired("noot.drums");
    assert_eq!(studio.app.doc().display_of(sine), BlockDisplay::Name, "by name, as a project starts");

    studio.run(Action::SetBlockDisplay(BlockDisplay::Contour));
    assert_eq!(studio.app.status, "Blocks are shown as: contour");
    studio.run(Action::SetLaneDisplay { module: drums, display: Some(BlockDisplay::Hits) });
    assert_eq!(studio.app.status, "Drum synth lane: blocks shown as hit grid");
    let doc = studio.app.doc();
    assert_eq!((doc.display_of(sine), doc.display_of(drums)), (BlockDisplay::Contour, BlockDisplay::Hits));

    studio.run(Action::SetLaneDisplay { module: drums, display: None });
    assert_eq!(studio.app.status, "Drum synth lane: blocks shown as in the rest of the project");
    assert_eq!(studio.app.doc().display_of(drums), BlockDisplay::Contour);

    studio.keys(&["Ctrl+Z", "Ctrl+Z", "Ctrl+Z"]);
    assert_eq!(studio.app.doc().display_of(sine), BlockDisplay::Name, "each choice is a step to undo");
}

#[test]
fn one_display_is_put_back_on_every_lane_in_one_step() {
    let (mut studio, sine, _) = sine_with_a_pattern();
    let drums = studio.add_wired("noot.drums");
    studio.run(Action::SetLaneDisplay { module: sine, display: Some(BlockDisplay::Roll) });
    studio.run(Action::SetLaneDisplay { module: drums, display: Some(BlockDisplay::Hits) });

    studio.run(Action::ClearLaneDisplays);
    assert!(studio.app.doc().lanes.iter().all(|lane| lane.display.is_none()));
    studio.keys(&["Ctrl+Z"]);
    let doc = studio.app.doc();
    assert_eq!((doc.display_of(sine), doc.display_of(drums)), (BlockDisplay::Roll, BlockDisplay::Hits));
}

#[test]
fn the_next_block_display_command_goes_through_them_all_and_round_again() {
    let (mut studio, ..) = sine_with_a_pattern();
    let next = studio.app.search("next block display").remove(0);
    let mut seen = Vec::new();
    for _ in 0..7 {
        studio.app.run_found(next.clone());
        seen.push(studio.app.doc().block_display);
    }
    use BlockDisplay::*;
    assert_eq!(seen, [Rhythm, Hits, Contour, Roll, Activity, Name, Rhythm]);
}

#[test]
fn a_new_project_draws_its_blocks_as_the_settings_say() {
    let mut studio = Studio::new();
    studio.run(Action::SetNewBlockDisplay(BlockDisplay::Rhythm));
    assert_eq!(studio.app.doc().block_display, BlockDisplay::Name, "the open project keeps its own choice");
    studio.start_empty();
    assert_eq!(studio.app.doc().block_display, BlockDisplay::Rhythm);

    studio.run(Action::SetBlockPreview(false));
    let next = Studio::in_folder(studio.folder.clone());
    let settings = next.app.settings();
    assert_eq!(
        (settings.block_display, settings.no_block_preview),
        (BlockDisplay::Rhythm, true),
        "both are remembered"
    );
}

#[test]
fn a_block_too_small_for_its_display_falls_back_to_a_simpler_one_down_to_the_name() {
    use BlockDisplay::*;
    // The room under the name of a block, how wide one row of its pattern is, and how many
    // different notes the pattern plays.
    let roomy = |display| display_that_fits(display, [200.0, 24.0], 3.0, 4);
    assert_eq!(BlockDisplay::ALL.map(roomy), BlockDisplay::ALL, "with room, each is drawn as chosen");

    let zoomed_out = |display| display_that_fits(display, [20.0, 24.0], 0.3, 4);
    assert_eq!([Roll, Contour, Hits, Rhythm].map(zoomed_out), [Activity; 4], "rows too narrow to tell apart");

    let short_lane = |display| display_that_fits(display, [200.0, 9.0], 3.0, 4);
    assert_eq!([Roll, Contour, Hits].map(short_lane), [Rhythm; 3], "no height for pitches or rows of hits");

    assert_eq!(display_that_fits(Hits, [200.0, 24.0], 3.0, 12), Rhythm, "more sounds than there are rows for");
    assert_eq!(display_that_fits(Roll, [200.0, 0.0], 3.0, 4), Name, "a folded lane has room for nothing");
    assert_eq!(display_that_fits(Activity, [5.0, 24.0], 0.1, 4), Name, "a sliver of a block");
}

#[test]
fn an_automation_track_for_a_switch_puts_it_on_the_nearest_of_its_positions() {
    let (mut studio, _, pattern) = sine_with_a_pattern();
    block_at(&mut studio, pattern, 0);
    let filter = studio.add("noot.filter");
    studio.run(Action::AddAutomation { module: filter, param: noot_modules::filter::KIND });
    // 0.9 of the way up a switch with three positions is nearest to the third.
    let track = studio.app.doc().automation[0].id;
    studio.run(Action::SetAutomationPoint { track, point: Some(0), tick: 0, knob: 0.9, done: true });
    studio.settle();

    studio.run(Action::Play);
    studio.sound(BEAT);
    assert_eq!(studio.app.moved(filter, noot_modules::filter::KIND), Some(2.0), "high pass");
}
