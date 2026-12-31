//! The song editor's timeline, worked with the mouse and the keys.

mod common;

use common::{CTRL, Display};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use noot_app::{Action, Selected, Tab};
use noot_core::TICKS_PER_BEAT as BEAT;
use noot_doc::BlockDisplay;
use noot_storage::midi_file::{MidiFile, MidiNote, MidiTrack};
use noot_ui::timeline::HEADS;

/// A project with a synth called Lead that has a 4 bar pattern, shown in the song editor.
/// The empty song is drawn 16 bars wide.
fn with_a_lane() -> Display {
    let mut display = Display::new();
    let synth = display.add("noot.synth", [200.0, 200.0]);
    display.run(Action::RenameModule { id: synth, name: "Lead".into() });
    display.run(Action::AddPattern(synth));
    display.run(Action::ShowTab(Tab::Song));
    display
}

#[test]
fn a_window_too_narrow_for_the_lanes_shows_none_and_shows_them_when_it_is_wide_again() {
    let mut display = Display::new();
    display.size = vec2(400.0, 700.0);
    display.add("noot.synth", [200.0, 200.0]);
    display.run(Action::ShowTab(Tab::Song));
    display.settle();
    assert_eq!(display.screen.timeline.beat, 0.0, "the song is not fitted into no room at all");

    display.size = vec2(1280.0, 700.0);
    display.settle();
    // 16 bars of an empty song, with a little room after them, across the grid.
    let wide = across(&display, 17.0) - across(&display, 1.0);
    assert!(wide > 500.0 && wide < 1280.0, "{wide}");
}

/// The same, with a block of the pattern on bars 5 to 8, and nothing selected.
fn with_a_block() -> Display {
    let mut display = with_a_lane();
    let pattern = display.app.doc().patterns[0].id;
    display.run(Action::AddBlock { pattern, start: 16 * BEAT });
    display.run(Action::Select(Selected::Nothing));
    display
}

#[test]
fn the_count_of_lanes_and_blocks_is_left_out_where_the_buttons_need_its_place() {
    let mut display = with_a_block();
    display.settle();
    assert!(display.shows("1 lanes - 1 blocks - 1 patterns"));

    display.size = vec2(1024.0, 640.0);
    display.settle();
    assert!(!display.shows("1 lanes - 1 blocks - 1 patterns"));
    assert_eq!(display.over_each_other(), Vec::<String>::new());
}

/// Where a bar of the song is across the screen. Bars are counted from 1 and may be part bars.
fn across(display: &Display, bar: f32) -> f32 {
    let view = &display.screen.timeline;
    HEADS + ((bar - 1.0) * 4.0 - view.first) * view.beat
}

/// The row of the timeline that has this name at its left: of the copies of the name on the
/// screen, the lowest one.
fn row(display: &Display, name: &str) -> f32 {
    display.all(name).iter().map(|at| at.y).fold(f32::MIN, f32::max)
}

/// A place on the lane of the Lead, at a bar.
fn on_lane(display: &Display, bar: f32) -> Pos2 {
    pos2(across(display, bar), row(display, "Lead") + 12.0)
}

/// The blocks of the Lead as (first bar, how many bars, bars into the pattern it starts).
fn blocks(display: &Display) -> Vec<(f32, f32, f32)> {
    let bars = |ticks: i64| ticks as f32 / (4 * BEAT) as f32;
    let lane = display.app.doc().lanes.first();
    lane.map_or(Vec::new(), |l| {
        l.blocks.iter().map(|b| (bars(b.start) + 1.0, bars(b.length), bars(b.offset))).collect()
    })
}

#[test]
fn the_song_editor_is_a_tab_and_f4_shows_it() {
    let mut display = Display::new();
    display.click_on("Song");
    assert_eq!(display.app.view.tab, Tab::Song);
    assert!(display.shows("Song editor") && display.shows("WHOLE SONG"));
    display.press(Key::F2);
    display.press(Key::F4);
    assert_eq!(display.app.view.tab, Tab::Song);
}

#[test]
fn every_module_but_the_output_has_a_lane() {
    let display = with_a_lane();
    assert!(display.shows("Lead") && display.shows("Simple synth"));
    assert_eq!(display.count("Main out"), 0);
    assert!(display.shows("1 lanes - 0 blocks - 1 patterns"));
}

#[test]
fn a_visualizer_has_no_lane_until_it_has_a_pattern() {
    let mut display = with_a_lane();
    let scope = display.add("noot.oscilloscope", [200.0, 400.0]);
    assert!(display.shows("Lead") && !display.shows("Oscilloscope"), "a visualizer has no use for patterns");
    assert!(display.shows("1 lanes - 0 blocks - 1 patterns"));

    // A project of before may have a pattern for a visualizer. Its lane is not hidden.
    display.run(Action::AddPattern(scope));
    display.run(Action::ShowTab(Tab::Song));
    assert!(display.shows("Oscilloscope") && display.shows("2 lanes - 0 blocks - 2 patterns"));
}

#[test]
fn a_double_click_on_a_lane_puts_a_block_at_the_bar_under_the_pointer() {
    let mut display = with_a_lane();
    display.double_click(on_lane(&display, 3.6));
    assert_eq!(blocks(&display), [(3.0, 4.0, 0.0)], "from the start of bar 3, as long as the pattern");
    assert!(display.shows("BLOCK") && display.shows("4 bars, played once"), "the new block is selected");
    assert!(display.count("Pattern 1") >= 2, "its name is on the block and in the panel");
}

#[test]
fn open_pattern_in_the_panel_of_a_block_goes_to_the_pattern_editor_whatever_pattern_was_in_it() {
    // The pattern of the block is the one that the pattern editor has already.
    let mut display = with_a_block();
    display.click(on_lane(&display, 6.0));
    display.click_on("Open pattern");
    assert_eq!(display.app.view.tab, Tab::Pattern);
}

#[test]
fn a_click_selects_a_block_and_a_click_beside_it_moves_the_cursor_there() {
    let mut display = with_a_block();
    assert!(display.shows("SONG"), "with nothing selected the panel is about the song");
    display.click(on_lane(&display, 6.0));
    assert!(matches!(display.app.view.selected, Selected::Block(_)));
    assert!(display.shows("Lead, from bar 5.1"));

    display.click(on_lane(&display, 11.2));
    assert_eq!(display.app.view.selected, Selected::Nothing);
    assert_eq!(display.app.view.song_cursor, 40 * BEAT, "the nearest bar line: bar 11");
    assert!(display.shows("bar 11.1"));
}

#[test]
fn a_block_is_dragged_along_its_lane_to_another_bar() {
    let mut display = with_a_block();
    display.drag(on_lane(&display, 6.0), on_lane(&display, 9.1));
    assert_eq!(blocks(&display), [(8.0, 4.0, 0.0)], "taken by bar 6 of its bars 5 to 8, and let go at bar 9");
    assert_eq!(display.app.undo_label(), Some("Move block"));
}

/// As `Display::drag`, with Ctrl held down all the way.
fn drag_with_ctrl(display: &mut Display, from: Pos2, to: Pos2) {
    let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: CTRL };
    display.frame(vec![Event::PointerMoved(from)], CTRL);
    display.frame(vec![button(from, true)], CTRL);
    display.frame(vec![Event::PointerMoved(from + (to - from) / 2.0)], CTRL);
    display.frame(vec![Event::PointerMoved(to)], CTRL);
    display.frame(vec![button(to, false)], CTRL);
    display.settle();
}

#[test]
fn a_drag_with_ctrl_leaves_the_block_and_puts_a_linked_copy_where_it_is_let_go() {
    let mut display = with_a_block();
    let (from, to) = (on_lane(&display, 5.5), on_lane(&display, 10.5));
    drag_with_ctrl(&mut display, from, to);
    assert_eq!(blocks(&display), [(5.0, 4.0, 0.0), (10.0, 4.0, 0.0)]);
    assert!(display.shows("2 linked copies play it") && display.shows("Make unique"));

    display.click_on("Make unique");
    let lane = &display.app.doc().lanes[0];
    assert_ne!(lane.blocks[0].pattern, lane.blocks[1].pattern);
    assert!(display.shows("The only block that plays it"));
}

#[test]
fn the_end_of_a_block_is_dragged_to_make_it_longer_and_the_start_to_trim_it() {
    let mut display = with_a_block();
    let just_inside = vec2(3.0, 0.0);
    display.drag(on_lane(&display, 9.0) - just_inside, on_lane(&display, 13.0));
    assert_eq!(blocks(&display), [(5.0, 8.0, 0.0)], "8 bars: the pattern twice");
    assert!(display.shows("8 bars, played 2 times"));

    display.drag(on_lane(&display, 5.0) + just_inside, on_lane(&display, 6.0));
    assert_eq!(blocks(&display), [(6.0, 7.0, 1.0)], "it starts a bar into the pattern, and ends where it did");
    assert!(display.shows("starts 1 bar in"));
}

#[test]
fn a_double_click_on_a_block_opens_its_pattern() {
    let mut display = with_a_block();
    display.double_click(on_lane(&display, 6.0));
    assert_eq!(display.app.view.tab, Tab::Pattern);
    assert!(display.shows("Pattern editor") && display.shows("Lead - Pattern 1"));
}

#[test]
fn a_drag_along_the_bar_numbers_sets_the_loop_and_a_click_there_puts_the_cursor() {
    let mut display = with_a_block();
    let bars = row(&display, "BARS");
    display.drag(pos2(across(&display, 5.1), bars), pos2(across(&display, 8.9), bars));
    assert_eq!(display.app.doc().loop_region, Some((16 * BEAT, 32 * BEAT)), "bars 5 to 8");

    display.click(pos2(across(&display, 3.0), bars));
    assert_eq!(display.app.view.song_cursor, 8 * BEAT);
    assert_eq!(display.app.doc().loop_region, Some((16 * BEAT, 32 * BEAT)), "a click leaves the loop alone");

    display.click_on("Loop");
    assert_eq!(display.app.doc().loop_region, None);
}

#[test]
fn a_double_click_on_the_sections_row_adds_a_marker_which_can_be_renamed_and_moved() {
    let mut display = with_a_block();
    let sections = row(&display, "SECTIONS");
    display.double_click(pos2(across(&display, 5.0), sections));
    assert!(display.shows("Part 1") && display.shows("SECTION"), "the new marker is selected");
    assert!(display.shows("from bar 5.1, 4 bars"), "its section runs to the end of the song");

    display.click_on("Loop this section");
    assert_eq!(display.app.doc().loop_region, Some((16 * BEAT, 32 * BEAT)));

    // Taken hold of three quarters of a bar into its section and moved by two bars: it is two
    // bars on, and not at bar 8, the bar nearest to where the pointer was let go.
    display.drag(pos2(across(&display, 5.75), sections), pos2(across(&display, 7.75), sections));
    assert_eq!(display.app.doc().markers[0].tick, 24 * BEAT, "from bar 5 to bar 7");
}

#[test]
fn a_drag_that_starts_after_the_last_section_moves_no_marker() {
    let mut display = with_a_block();
    // The song ends with bar 8, and so does the section of the marker at bar 5.
    display.run(Action::AddMarker { tick: 16 * BEAT, name: "Verse".into() });
    let sections = row(&display, "SECTIONS");
    display.drag(pos2(across(&display, 12.0), sections), pos2(across(&display, 14.0), sections));
    assert_eq!(display.app.doc().markers[0].tick, 16 * BEAT);
}

#[test]
fn a_section_is_copied_to_the_cursor_with_the_blocks_under_it() {
    let mut display = with_a_block();
    display.run(Action::AddMarker { tick: 16 * BEAT, name: "Verse".into() });
    display.click(pos2(across(&display, 1.0), row(&display, "BARS")));
    display.click_on("Verse");
    display.click_on("Copy it to the cursor");
    assert_eq!(blocks(&display), [(1.0, 4.0, 0.0), (9.0, 4.0, 0.0)], "a copy at the start, and the first moved on");
    assert_eq!(display.count("Verse"), 3, "two sections, and the name of the selected one in the panel");
}

#[test]
fn a_double_click_on_the_tempo_row_adds_a_change_of_tempo_that_the_panel_steps() {
    let mut display = with_a_block();
    let tempo = row(&display, "TEMPO");
    display.double_click(pos2(across(&display, 9.0), tempo));
    assert!(display.shows("CHANGE") && display.shows("At bar 9.1"));
    assert_eq!(display.app.doc().tempo_at(32 * BEAT), 120.0, "it starts as the tempo that was there");

    for _ in 0..3 {
        display.click(display.beside("Tempo", "+"));
    }
    assert_eq!(display.app.doc().tempo_at(32 * BEAT), 123.0);
    assert_eq!(display.app.doc().tempo_at(31 * BEAT), 120.0);
    assert!(display.shows("123.00"), "on the tempo row");

    display.press(Key::Delete);
    assert!(display.app.doc().changes.is_empty());
}

#[test]
fn the_m_and_s_of_a_lane_mute_and_solo_its_module() {
    let mut display = with_a_block();
    let lane = row(&display, "Lead");
    let on_the_lane = |display: &Display, letter: &str| {
        display.all(letter).into_iter().find(|at| (at.y - lane).abs() < 12.0 && at.x < HEADS).unwrap()
    };
    display.click(on_the_lane(&display, "M"));
    assert!(display.app.doc().modules[1].mute);
    display.click(on_the_lane(&display, "S"));
    assert!(display.app.doc().modules[1].solo);
}

#[test]
fn a_lane_is_folded_with_the_arrow_by_its_name() {
    let mut display = with_a_block();
    let arrow = pos2(24.0, row(&display, "Lead") + 7.0);
    display.click(arrow);
    assert!(!display.shows("Simple synth"), "a folded lane has room for its name only");
    assert_eq!(display.count("Pattern 1"), 0, "and its blocks are bars with no names");
    display.click(pos2(24.0, row(&display, "Lead")));
    assert!(display.shows("Simple synth") && display.shows("Pattern 1"));
}

#[test]
fn the_zoom_buttons_show_more_or_less_of_the_song_and_fit_shows_all_of_it() {
    let mut display = with_a_block();
    let fitted = display.screen.timeline.beat;
    display.click(display.beside("Song editor", "+"));
    assert!((display.screen.timeline.beat / fitted - 1.25).abs() < 0.001);
    display.click(display.beside("Song editor", "-"));
    display.click(display.beside("Song editor", "-"));
    assert!(display.screen.timeline.beat < fitted);
    display.click_on("Fit");
    assert_eq!(display.screen.timeline.beat, fitted);
}

#[test]
fn a_long_song_that_was_fitted_shows_less_of_each_beat_after_zooming_out() {
    let mut display = with_a_block();
    // A block 1000 bars into the song: fitted, a beat is less than a point wide.
    let pattern = display.app.doc().patterns[0].id;
    display.run(Action::AddBlock { pattern, start: 4000 * BEAT });
    display.click_on("Fit");
    let fitted = display.screen.timeline.beat;
    assert!(fitted < 1.0, "{fitted}");
    display.click(display.beside("Song editor", "-"));
    assert!((display.screen.timeline.beat / fitted - 0.8).abs() < 0.001, "it zooms out, as from any other width");

    // The wheel with Ctrl, or two fingers that close, do the same over the song.
    let over_the_song = pos2(HEADS + 100.0, row(&display, "Lead"));
    display.frame(vec![Event::PointerMoved(over_the_song), Event::Zoom(0.5)], Modifiers::NONE);
    assert!((display.screen.timeline.beat / fitted - 0.4).abs() < 0.001);

    // A song of 25 000 bars is fitted with beats that are narrower than zooming goes. From
    // there "-" and the wheel leave the view as it is: they do not zoom in.
    display.run(Action::AddBlock { pattern, start: 100_000 * BEAT });
    display.click_on("Fit");
    let fitted = display.screen.timeline.beat;
    assert!(fitted < 0.05, "{fitted}");
    display.click(display.beside("Song editor", "-"));
    display.frame(vec![Event::PointerMoved(over_the_song), Event::Zoom(0.5)], Modifiers::NONE);
    assert_eq!(display.screen.timeline.beat, fitted);
}

#[test]
fn space_plays_the_song_and_the_display_shows_where_it_has_got_to() {
    let mut display = with_a_block();
    assert!(display.shows("BAR . BEAT") && display.shows("1.1"));
    display.play_on(2048);
    display.press(Key::Space);
    display.play_on(24_000 * 5 + 2400);
    assert!(display.app.playing());
    assert!(display.shows("2.2"), "5 beats in is the second beat of bar 2");

    // The song ends with its last block, at the end of bar 8.
    display.play_on(24_000 * 30);
    assert!(!display.app.playing());
}

#[test]
fn the_keys_of_the_song_editor_work_on_what_is_selected() {
    let mut display = with_a_block();
    display.click(on_lane(&display, 6.0));
    display.press_with(CTRL, Key::D);
    assert_eq!(blocks(&display), [(5.0, 4.0, 0.0), (9.0, 4.0, 0.0)]);
    display.press(Key::Delete);
    assert_eq!(blocks(&display), [(5.0, 4.0, 0.0)]);
    display.press_with(Modifiers::NONE, Key::Home);
    display.press(Key::ArrowRight);
    assert_eq!(display.app.view.song_cursor, 4 * BEAT);
}

/// A project with a synth called Lead whose pattern holds two notes, a block of the pattern
/// on bars 5 to 8, and nothing selected.
fn with_a_block_of_notes() -> Display {
    let mut display = Display::new();
    let synth = display.add("noot.synth", [200.0, 200.0]);
    display.run(Action::RenameModule { id: synth, name: "Lead".into() });
    display.run(Action::AddPattern(synth));
    display.run(Action::ShowTab(Tab::Pattern));
    display.run(Action::EnterNote(0));
    display.run(Action::EnterNote(4));
    display.run(Action::ShowTab(Tab::Song));
    let pattern = display.app.doc().patterns[0].id;
    display.run(Action::AddBlock { pattern, start: 16 * BEAT });
    display.run(Action::Select(Selected::Nothing));
    display
}

/// The name of the Lead at the left of its lane.
fn name_of_the_lane(display: &Display) -> Pos2 {
    pos2(display.all("Lead")[0].x, row(display, "Lead"))
}

const MENU: &str = "HOW PATTERN BLOCKS ARE DRAWN - THIS PROJECT";

#[test]
fn the_blocks_button_chooses_what_is_drawn_inside_the_blocks_of_the_project() {
    let mut display = with_a_block_of_notes();
    assert!(!display.shows(MENU));
    display.click_on("Blocks: Name");
    assert!(display.shows(MENU) && display.shows("a tick for each note start"), "each with what it shows");
    assert!(display.shows("no lane has its own"));

    display.click_on("Rhythm strip");
    assert_eq!(display.app.doc().block_display, BlockDisplay::Rhythm);
    assert!(!display.shows(MENU), "the menu shuts");
    assert!(display.shows("Blocks: Rhythm strip"), "and the button says what was chosen");
}

#[test]
fn a_right_click_on_the_name_of_a_lane_chooses_for_that_lane_alone() {
    let mut display = with_a_block_of_notes();
    display.right_click(name_of_the_lane(&display));
    assert!(display.shows("BLOCKS ON THE LEAD LANE") && display.shows("Same as the project (Name)"));

    display.click_on("Mini piano roll");
    let doc = display.app.doc();
    assert_eq!((doc.lanes[0].display, doc.block_display), (Some(BlockDisplay::Roll), BlockDisplay::Name));
    assert_eq!(display.app.status, "Lead lane: blocks shown as mini piano roll");
    assert!(display.shows("Simple synth - piano roll"), "the lane says how it draws its blocks");

    display.right_click(name_of_the_lane(&display));
    display.click_on("Same as the project (Name)");
    assert_eq!(display.app.doc().lanes[0].display, None);
    assert!(display.shows("Simple synth") && !display.shows("Simple synth - piano roll"));
}

#[test]
fn use_this_on_every_lane_takes_the_choices_of_the_lanes_away() {
    let mut display = with_a_block_of_notes();
    let lead = display.app.doc().lanes[0].module;
    display.run(Action::SetLaneDisplay { module: lead, display: Some(BlockDisplay::Contour) });
    display.click_on("Blocks: Name");
    assert!(display.shows("1 lane has its own"));
    display.click_on("Use this on every lane");
    assert_eq!(display.app.doc().lanes[0].display, None);
}

#[test]
fn a_block_is_drawn_in_each_of_the_ways_and_its_lane_says_which() {
    let mut display = with_a_block_of_notes();
    let lead = display.app.doc().lanes[0].module;
    let said = ["name", "rhythm", "hits", "contour", "piano roll", "activity"];
    for (wanted, said) in BlockDisplay::ALL.into_iter().zip(said) {
        display.run(Action::SetLaneDisplay { module: lead, display: Some(wanted) });
        display.settle();
        assert!(display.shows(&format!("Simple synth - {said}")), "{wanted:?}");
        assert!(display.shows("Pattern 1"), "the name of the block is there whatever is drawn under it");
    }
}

#[test]
fn pointing_at_a_block_shows_a_bigger_picture_of_what_is_in_it() {
    let mut display = with_a_block_of_notes();
    let preview = "The pattern once through, as: mini piano roll";
    assert!(!display.shows(preview));
    display.rest_on(on_lane(&display, 6.0));
    assert!(display.shows("4 bars, 2 notes") && display.shows(preview), "by name, the notes are what is shown");

    display.rest_on(on_lane(&display, 2.0));
    assert!(!display.shows(preview), "not where there is no block");

    display.run(Action::SetBlockDisplay(BlockDisplay::Rhythm));
    display.rest_on(on_lane(&display, 6.5));
    assert!(display.shows("The pattern once through, as: rhythm strip"), "otherwise, what the lane draws");

    display.run(Action::SetBlockPreview(false));
    display.rest_on(on_lane(&display, 7.0));
    assert!(!display.shows("4 bars, 2 notes"), "and it can be turned off");
}

// ---- The blocks of a long file player

/// The wave that is drawn on the lane of the Lead between two bars: for each point across,
/// how far across it is and how tall the wave is there. The lines of the bars are left out.
fn wave_on_the_lane(display: &Display, bars: std::ops::Range<f32>) -> Vec<(f32, f32)> {
    let across = across(display, bars.start) + 2.0..=across(display, bars.end) - 2.0;
    let lane = row(display, "Lead");
    display.uprights_in(Rect::from_x_y_ranges(across, lane - 12.0..=lane + 40.0))
}

#[test]
fn the_block_of_a_long_file_has_the_name_of_the_file_and_its_wave_where_the_file_is_in_the_song() {
    let mut display = Display::new();
    let player = display.add("noot.file", [200.0, 200.0]);
    display.run(Action::RenameModule { id: player, name: "Lead".into() });
    let path = display.quiet_then_loud("halves.wav");
    display.run(Action::LoadSample { module: player, slot: 0, path });
    display.app.wait();
    // The file is two seconds long, which is a bar at 120 beats a minute.
    display.run(Action::AddBlockOn { module: player, start: 4 * BEAT });
    display.run(Action::ShowTab(Tab::Song));
    assert_eq!(blocks(&display), [(2.0, 1.0, 0.0)]);
    assert!(display.shows("halves.wav") && !display.shows("Pattern 1"), "the block has the name of the file");

    // The first half of the file is silent, which is a thin line. The second half is loud.
    let (quiet, loud) = (wave_on_the_lane(&display, 2.0..2.45), wave_on_the_lane(&display, 2.55..3.0));
    assert!(quiet.len() > 30 && quiet.iter().all(|(_, tall)| *tall <= 1.0));
    assert!(loud.len() > 30 && loud.iter().all(|(_, tall)| *tall > 8.0));

    // A block that starts a beat later plays the file from a beat in: the wave stays where
    // it was, and what is before the block is not drawn.
    let block = display.app.doc().lanes[0].blocks[0].id;
    display.run(Action::TrimBlock { id: block, start: 5 * BEAT, done: true });
    assert!(display.shows("0.75 bars") && display.shows("starts 0.25 bars into the file"), "the panel says so");
    assert!(wave_on_the_lane(&display, 2.0..2.25).is_empty());
    assert!(wave_on_the_lane(&display, 2.25..2.45).iter().all(|(_, tall)| *tall <= 1.0));
    assert!(wave_on_the_lane(&display, 2.55..3.0).iter().all(|(_, tall)| *tall > 8.0));

    // Its pattern holds nothing, so pointing at the block shows no bigger picture of it.
    display.rest_on(on_lane(&display, 2.6));
    assert!(!display.shows("The pattern once through, as: mini piano roll"));
}

// ---- Polymeter and fit

/// The Lead with a pattern of three beats, and a block of it at bar 5 that is left selected.
fn with_a_block_of_three_beats() -> (Display, noot_doc::Id, noot_doc::Id) {
    let mut display = with_a_lane();
    display.run(Action::SetRows(12));
    let pattern = display.app.doc().patterns[0].id;
    display.run(Action::AddBlock { pattern, start: 16 * BEAT });
    let block = display.app.doc().lanes[0].blocks[0].id;
    (display, pattern, block)
}

#[test]
fn a_block_says_beside_its_name_how_its_pattern_goes_against_the_bars_of_the_song() {
    let (mut display, pattern, block) = with_a_block_of_three_beats();
    // Seven eighths: three and a half beats.
    display.run(Action::SetRows(14));
    display.run(Action::SetTimeSignature(7, 8));
    display.run(Action::ResizeBlock { id: block, length: 32 * BEAT, done: true });
    assert!(display.shows("7/8 - lines up every 7 bars"));
    assert!(display.shows("Lines up with the bars every 7 bars"), "and its panel says so too");

    display.run(Action::SetBlockRestart { id: block, bars: 1 });
    assert!(display.shows("starts again every bar") && !display.shows("7/8 - lines up every 7 bars"));
    assert!(display.shows("8 bars, started 8 times"), "its panel counts the starts");

    // Fitted so that its seven eighths last four beats, it is a bar long and does not drift.
    display.run(Action::SetBlockRestart { id: block, bars: 0 });
    display.run(Action::SetFit { pattern, fit: "7:8".into() });
    assert!(display.shows("fit 7:8"));
}

#[test]
fn the_panel_of_a_block_sets_the_fit_of_its_pattern_and_starts_it_again_on_the_bar() {
    let (mut display, pattern, block) = with_a_block_of_three_beats();
    let of = |display: &Display| {
        (display.app.doc().pattern(pattern).unwrap().fit, display.app.doc().block(block).unwrap().1.restart)
    };
    assert!(display.shows("AGAINST THE SONG") && display.shows("off"));
    // The field for the fit is at the right of its label.
    let field = display.find("Fit, as in 3:4");
    display.click(pos2(common::SCREEN.x - 60.0, field.y));
    display.type_text("3:4");
    display.press(Key::Enter);
    assert_eq!(of(&display), (Some((3, 4)), 0));
    // The block is as long as it was: three beats, which is now three quarters of its pattern.
    assert!(display.shows("3:4") && display.shows("0.75 bars, played 0.75 times"));
    // A block that is wide enough says the fit beside its name.
    display.run(Action::ResizeBlock { id: block, length: 8 * BEAT, done: true });
    assert!(display.shows("fit 3:4") && display.shows("2 bars, played 2 times"));

    display.click(display.beside("Start again on the bar", "+"));
    display.click(display.beside("Start again on the bar", "+"));
    assert_eq!(of(&display), (Some((3, 4)), 2));
    assert!(display.shows("2 bars"));
    display.click(display.beside("Start again on the bar", "-"));
    display.click(display.beside("Start again on the bar", "-"));
    display.click(display.beside("Start again on the bar", "-"));
    assert_eq!(of(&display).1, 0, "it does not go below off");

    // The pattern editor says the fit beside the length of the pattern, which is written as it was.
    display.run(Action::ShowTab(Tab::Pattern));
    assert!(display.shows("0.75 bars, fit 3:4"));
}

/// As `Display::drag`, with Alt held down all the way.
fn drag_with_alt(display: &mut Display, from: Pos2, to: Pos2) {
    let alt = Modifiers::ALT;
    let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: alt };
    display.frame(vec![Event::PointerMoved(from)], alt);
    display.frame(vec![button(from, true)], alt);
    display.frame(vec![Event::PointerMoved(from + (to - from) / 2.0)], alt);
    display.frame(vec![Event::PointerMoved(to)], alt);
    display.frame(vec![button(to, false)], alt);
    display.settle();
}

#[test]
fn the_end_of_a_block_dragged_with_alt_fits_its_pattern_to_the_new_length() {
    let (mut display, pattern, _) = with_a_block_of_three_beats();
    assert_eq!(blocks(&display), [(5.0, 0.75, 0.0)]);
    // From the end of its third beat to the end of the bar.
    let (from, to) = (on_lane(&display, 5.75) - vec2(3.0, 0.0), on_lane(&display, 6.0));
    drag_with_alt(&mut display, from, to);
    assert_eq!(blocks(&display), [(5.0, 1.0, 0.0)]);
    assert_eq!(display.app.doc().pattern(pattern).unwrap().fit, Some((3, 4)));
    assert!(display.shows("3:4") && display.shows("1 bar, played once"), "the panel says so");

    // Without Alt the same drag makes the block longer, and its pattern is left as it is.
    display.drag(on_lane(&display, 6.0) - vec2(3.0, 0.0), on_lane(&display, 7.0));
    assert_eq!(blocks(&display), [(5.0, 2.0, 0.0)]);
    assert_eq!(display.app.doc().pattern(pattern).unwrap().fit, Some((3, 4)));
}

/// The lines drawn straight up and down inside the block of the Lead between two bars, under
/// its name: how far across each is. The bar lines of the song are left out.
fn marks_in_the_block(display: &Display, bars: std::ops::Range<f32>) -> Vec<f32> {
    let lane = row(display, "Lead");
    let across = across(display, bars.start) + 2.0..=across(display, bars.end) - 2.0;
    let marks = display.uprights_in(Rect::from_x_y_ranges(across, lane - 12.0..=lane + 40.0));
    // A bar line of the song is as tall as the lane, and a mark of a block is shorter.
    marks.iter().filter(|(_, tall)| *tall < 32.0).map(|(x, _)| *x).collect()
}

#[test]
fn a_block_draws_a_line_where_its_pattern_starts_again_and_ticks_for_the_beats_of_a_fitted_pattern() {
    let (mut display, pattern, block) = with_a_block_of_three_beats();
    display.run(Action::ResizeBlock { id: block, length: 8 * BEAT, done: true });
    // Where a beat of the song is across the screen, counted from the start of the block.
    let (start, wide) = (across(&display, 5.0), across(&display, 5.25) - across(&display, 5.0));
    let beat = |beats: f32| start + beats * wide;
    let near = |marks: &[f32], places: &[f32]| {
        marks.len() == places.len() && marks.iter().zip(places).all(|(mark, place)| (mark - place).abs() < 0.6)
    };
    // The pattern starts again after three beats and after six.
    let marks = marks_in_the_block(&display, 5.0..7.0);
    assert!(near(&marks, &[beat(3.0), beat(6.0)]), "{marks:?}");

    // Started again at every bar, it also starts again at the bar line, and then three beats on.
    display.run(Action::SetBlockRestart { id: block, bars: 1 });
    let marks = marks_in_the_block(&display, 5.0..7.0);
    assert!(near(&marks, &[beat(3.0), beat(4.0), beat(7.0)]), "{marks:?}");

    // Fitted three to four, it is a bar long, and has a tick for each of its own beats.
    display.run(Action::SetBlockRestart { id: block, bars: 0 });
    display.run(Action::SetFit { pattern, fit: "3:4".into() });
    let marks = marks_in_the_block(&display, 5.0..6.0);
    let third = 4.0 / 3.0;
    assert!(near(&marks, &[beat(third), beat(2.0 * third)]), "{marks:?}");
}

#[test]
fn while_the_song_plays_a_block_whose_pattern_goes_round_shows_how_far_through_it_is() {
    let (mut display, _, block) = with_a_block_of_three_beats();
    display.run(Action::ResizeBlock { id: block, length: 8 * BEAT, done: true });
    // The disc is at the bottom right of the block, which ends at bar 7.
    let lane = row(&display, "Lead");
    let corner = Rect::from_x_y_ranges(across(&display, 7.0) - 22.0..=across(&display, 7.0), lane..=lane + 40.0);
    let wedges = |display: &Display| -> Vec<Vec<Pos2>> {
        display.filled.iter().filter(|shape| shape.iter().all(|point| corner.contains(*point))).cloned().collect()
    };
    assert!(wedges(&display).is_empty(), "nothing while the song does not play");

    // Played from a beat and a half before the block ends: its third time round began half
    // a beat before that, so it is a third of the way through.
    display.play_on(2048);
    display.run(Action::SetSongCursor(16 * BEAT + 6 * BEAT + BEAT / 2));
    display.run(Action::PlayFromCursor);
    display.play_on(12_000);
    let beats = display.app.song_position().unwrap() as f64 / BEAT as f64;
    assert!((beats - 23.0).abs() < 0.01, "a beat before the block ends: {beats}");
    let drawn = wedges(&display);
    assert_eq!(drawn.len(), 1, "one piece of the disc is filled: less than half of it");
    // The piece goes from the top of the disc round to a third of the way: below and to the
    // right of its middle.
    let (middle, end) = (drawn[0][0], *drawn[0].last().unwrap());
    assert!(end.x > middle.x + 3.0 && end.y > middle.y + 1.5, "{middle:?} {end:?}");
}

#[test]
fn a_midi_file_is_imported_from_the_panel_beside_the_song() {
    let mut display = Display::new();
    let mut tune = MidiFile { beat: 96, ..Default::default() };
    let note = MidiNote { start: 0, key: 60, length: 96, velocity: 100 };
    tune.tracks.push(MidiTrack { name: "Flute".into(), channel: 0, notes: vec![note] });
    std::fs::write(display.folder.join("tune.mid"), tune.write()).unwrap();
    display.run(Action::ShowTab(Tab::Song));
    display.click_on("Import a MIDI file");
    display.run(Action::PickerGo(display.folder.clone()));
    display.click_on("tune.mid");
    assert_eq!(display.app.status, "tune.mid: 1 part, 1 note");
    assert!(display.shows("Flute"), "it has a lane");

    display.run(Action::Select(Selected::Nothing));
    display.click_on("Export a MIDI file");
    assert!(display.shows("Export the notes of the song as a MIDI file"));
}

// ---- Automation tracks

/// The Lead with an automation track for its mix: level, a quarter of the way up the knob.
fn with_automation() -> Display {
    let mut display = with_a_lane();
    let lead = display.app.doc().modules.iter().find(|module| module.name == "Lead").unwrap().id;
    display.run(Action::AddAutomation { module: lead, param: noot_modules::synth::MIX });
    let track = display.app.doc().automation[0].id;
    display.run(Action::SetAutomationPoint { track, point: Some(0), tick: 0, knob: 0.25, done: true });
    display
}

/// A place in the row of the track: at a bar, and so far up the knob. The row is 40 high,
/// and its line has the 26 in the middle of that.
fn on_track(display: &Display, bar: f32, knob: f32) -> Pos2 {
    pos2(across(display, bar), row(display, "Lead mix") + 13.0 - 26.0 * knob)
}

/// The corners of the track as (bar, how far up the knob to the nearest twentieth: a place
/// on the screen is found to half a pixel).
fn corners(display: &Display) -> Vec<(f32, f32)> {
    let round = |x: f32, parts: f32| (x * parts).round() / parts;
    let points = &display.app.doc().automation[0].line.points;
    let bar = |tick: i64| round(tick as f32 / (4 * BEAT) as f32 + 1.0, 100.0);
    points.iter().map(|(tick, knob)| (bar(*tick), round(*knob, 20.0))).collect()
}

#[test]
fn an_automation_track_is_a_row_under_the_lane_of_its_module_and_a_folded_lane_hides_it() {
    let mut display = with_automation();
    let (lane, track) = (row(&display, "Lead"), row(&display, "Lead mix"));
    assert!(track > lane && track < lane + 60.0, "the row is right under the lane: {lane} {track}");
    // Its line is level across the grid, a quarter of the way up.
    let level = on_track(&display, 1.0, 0.25).y;
    let across_the_grid = |curve: &&Vec<Pos2>| curve.iter().all(|at| (at.y - level).abs() < 1.0) && curve[0].x <= HEADS;
    assert_eq!(display.curves.iter().filter(across_the_grid).count(), 1);

    // The arrow at the left of the lane folds it, and the row of the track goes with it.
    display.click(pos2(24.0, lane + 7.0));
    assert!(!display.shows("Lead mix"));
    display.click(pos2(24.0, row(&display, "Lead")));
    assert!(display.shows("Lead mix"));
}

#[test]
fn the_line_of_an_automation_track_is_drawn_with_the_mouse() {
    let mut display = with_automation();
    // A click makes a corner.
    display.click(on_track(&display, 5.0, 1.0));
    assert_eq!(corners(&display), [(1.0, 0.25), (5.0, 1.0)]);
    assert_eq!(display.app.undo_label(), Some("Draw the automation track of Lead mix"));
    let said = display.starting("Lead mix is ").0;
    assert!(said.ends_with(" at bar 5, beat 1"), "the status line says where the corner is: {said}");

    // A drag moves the corner it starts on.
    display.drag(on_track(&display, 5.0, 1.0), on_track(&display, 9.0, 0.5));
    assert_eq!(corners(&display), [(1.0, 0.25), (9.0, 0.5)]);
    // A drag that starts where there is no corner makes one, and moves that.
    display.drag(on_track(&display, 3.0, 0.0), on_track(&display, 4.0, 0.0));
    assert_eq!(corners(&display), [(1.0, 0.25), (4.0, 0.0), (9.0, 0.5)]);
    // A corner does not go past the one after it: it stops just before bar 9.
    display.drag(on_track(&display, 4.0, 0.0), on_track(&display, 12.0, 0.0));
    assert_eq!(corners(&display), [(1.0, 0.25), (9.0, 0.0), (9.0, 0.5)]);
    let points = &display.app.doc().automation[0].line.points;
    assert_eq!(points[1].0, points[2].0 - 1);

    // A right-click takes a corner out. The line keeps its last corner.
    display.right_click(on_track(&display, 9.0, 0.5));
    display.right_click(on_track(&display, 9.0, 0.0));
    assert_eq!(corners(&display), [(1.0, 0.25)]);
    display.right_click(on_track(&display, 1.0, 0.25));
    assert_eq!(corners(&display), [(1.0, 0.25)]);
    assert!(display.shows("The line of Lead mix keeps one corner. The x at the left of its row deletes the track"));
}

#[test]
fn the_automation_track_of_a_module_that_has_no_lane_is_after_the_lanes() {
    let mut display = with_automation();
    // The main output has no lane in the song.
    let out = display.main_out();
    display.run(Action::AddAutomation { module: out, param: 0 });
    let name = display.app.setting_name(out, 0);
    assert!(row(&display, &name) > row(&display, "Lead mix"), "{name}");
}

#[test]
fn a_corner_of_an_automation_track_goes_to_the_snap_of_the_song_unless_shift_is_held() {
    let mut display = with_automation();
    display.click(on_track(&display, 5.4, 1.0));
    assert_eq!(corners(&display), [(1.0, 0.25), (5.0, 1.0)], "the nearest bar");
    display.click_with(Modifiers::SHIFT, on_track(&display, 7.4, 1.0));
    let free = corners(&display)[2].0;
    assert!((free - 7.4).abs() < 0.05, "{free}");
}

#[test]
fn the_x_at_the_left_of_an_automation_track_deletes_it() {
    let mut display = with_automation();
    display.click(display.beside("Lead mix", "x"));
    assert!(display.app.doc().automation.is_empty() && !display.shows("Lead mix"));
    assert_eq!(display.app.undo_label(), Some("Delete the automation track of Lead mix"));
}
