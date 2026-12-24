//! Groups in the module editor: the box of a group, its frame while it is open, and the
//! panel of a group.

mod common;

use common::{CTRL, Display};
use egui::{Key, Modifiers, vec2};
use noot_app::{Action, Selected, Tab};
use noot_doc::{Id, Plays};

/// A new project with two synths, Kick above Snare, to the left of the main output.
fn two_synths() -> (Display, Id, Id) {
    let mut display = Display::new();
    let kick = display.add("noot.synth", [200.0, 120.0]);
    display.run(Action::RenameModule { id: kick, name: "Kick".into() });
    let snare = display.add("noot.synth", [200.0, 260.0]);
    display.run(Action::RenameModule { id: snare, name: "Snare".into() });
    display.run(Action::Select(Selected::Nothing));
    (display, kick, snare)
}

/// The two synths in a group called Drums, which is selected: it is open, and its panel is
/// beside the floor.
fn drums() -> (Display, Id, Id, Id) {
    let (mut display, kick, snare) = two_synths();
    display.run(Action::Select(Selected::Module(kick)));
    display.run(Action::SelectAlso(snare));
    display.run(Action::GroupSelected);
    let Selected::Group(group) = display.app.view.selected else { panic!("no group is selected") };
    display.run(Action::RenameGroup { id: group, name: "Drums".into() });
    (display, kick, snare, group)
}

/// Where a text is on the floor. With a panel open, the other copy is in the panel.
fn on_the_floor(display: &Display, text: &str) -> egui::Pos2 {
    display.all(text)[0]
}

#[test]
fn shift_and_a_click_picks_one_more_module_and_ctrl_g_makes_a_group_of_them() {
    let (mut display, kick, snare) = two_synths();
    display.click_on("Kick");
    display.click_with(Modifiers::SHIFT, on_the_floor(&display, "Snare"));
    assert_eq!(display.app.picked(), [kick, snare]);

    display.press_with(CTRL, Key::G);
    let Selected::Group(group) = display.app.view.selected else { panic!("the new group is not selected") };
    assert_eq!(display.app.doc().members(group).count(), 2);
    assert!(display.shows("- group - 2 modules") && display.shows("3 modules - 0 links - 1 groups"));
    let name = on_the_floor(&display, "Group 1");
    assert!(name.y < on_the_floor(&display, "Kick").y, "its name is on the frame, above what is in it");
}

#[test]
fn the_group_button_in_the_tools_groups_what_is_selected() {
    let (mut display, kick, _) = two_synths();
    display.click_on("Group");
    assert!(display.shows("Select what goes into the group first: Shift and a click picks one more"));
    display.click_on("Kick");
    display.click_on("Group");
    assert!(display.app.doc().module(kick).unwrap().group.is_some());
}

#[test]
fn a_group_is_one_box_unless_it_or_something_in_it_is_selected() {
    let (mut display, _, snare, group) = drums();
    assert!(display.shows("- group - 2 modules"), "a new group is selected, so it is open");

    display.run(Action::Select(Selected::Nothing));
    assert!(display.shows("Group - 2 modules"), "one box, which says what it holds");
    assert_eq!(display.count("Kick"), 0, "the boxes of the modules in it are not on the floor");

    // A click on the box selects the group, which opens it.
    display.click_on("Drums");
    assert_eq!(display.app.view.selected, Selected::Group(group));
    assert!(display.shows("- group - 2 modules") && display.count("Kick") == 3, "on the floor, and twice in its panel");

    // It stays open while a module in it is selected, and shuts when one outside it is.
    display.click(on_the_floor(&display, "Snare"));
    assert_eq!(display.app.view.selected, Selected::Module(snare));
    assert!(display.shows("- group - 2 modules"));
    display.click_on("Main out");
    assert!(display.shows("Group - 2 modules") && display.count("Kick") == 0);
}

#[test]
fn a_double_click_on_a_group_keeps_it_open_and_another_lets_it_shut_again() {
    let (mut display, .., group) = drums();
    display.run(Action::Select(Selected::Nothing));
    // On its box. The first click opens it, and the second is still for the group: not for
    // the module that the box hid, which a double click would show in full.
    display.double_click(on_the_floor(&display, "Drums"));
    assert!(display.app.doc().group(group).unwrap().kept_open);
    assert_eq!(display.app.view.selected, Selected::Group(group), "the kick, which the box hid, is not selected");
    display.run(Action::Select(Selected::Nothing));
    assert!(display.shows("- group, kept open - 2 modules"), "open, with nothing selected");

    // On the strip with its name.
    display.double_click(on_the_floor(&display, "Drums"));
    assert!(!display.app.doc().group(group).unwrap().kept_open);
    display.run(Action::Select(Selected::Nothing));
    assert!(display.shows("Group - 2 modules") && display.count("Kick") == 0, "one box again");
}

#[test]
fn the_switch_in_the_panel_of_a_group_keeps_it_open() {
    let (mut display, .., group) = drums();
    display.click_on("Keep open");
    assert!(display.app.doc().group(group).unwrap().kept_open);
    assert!(display.shows("Drums stays open, whatever is selected"));
    display.click_on("Main out");
    assert!(display.shows("- group, kept open - 2 modules"));

    display.click(on_the_floor(&display, "Drums"));
    display.click_on("Keep open");
    assert!(!display.app.doc().group(group).unwrap().kept_open);
}

#[test]
fn the_box_of_a_group_is_dragged_to_move_everything_in_it_and_it_stays_one_box() {
    let (mut display, kick, snare, _) = drums();
    display.run(Action::Select(Selected::Nothing));
    let (name, kick_was, snare_was) =
        (on_the_floor(&display, "Drums"), display.place_of(kick), display.place_of(snare));
    display.drag(name, name + vec2(60.0, 40.0));
    assert_eq!(display.place_of(kick), kick_was + vec2(60.0, 40.0));
    assert_eq!(display.place_of(snare), snare_was + vec2(60.0, 40.0));
    assert_eq!(on_the_floor(&display, "Drums"), name + vec2(60.0, 40.0), "the box went with the pointer");
    assert_eq!(display.app.view.selected, Selected::Nothing, "a drag selects nothing");
    assert!(display.shows("Group - 2 modules"), "so it is still one box");

    display.click_on("Undo");
    assert_eq!(display.place_of(kick), kick_was, "the whole drag is one step");
}

#[test]
fn a_link_let_go_where_a_module_is_hidden_in_a_group_does_not_go_to_that_module() {
    // A kick with a delay under it, called Echo, in a group. The box of the group is where
    // the kick is, so nothing is drawn where the echo stands.
    let mut display = Display::new();
    let kick = display.add("noot.synth", [200.0, 120.0]);
    let echo = display.add("noot.delay", [200.0, 260.0]);
    display.run(Action::RenameModule { id: echo, name: "Echo".into() });
    display.run(Action::SelectAlso(kick));
    display.run(Action::GroupSelected);
    let Selected::Group(group) = display.app.view.selected else { panic!("no group is selected") };
    let where_the_echo_is = on_the_floor(&display, "Echo");
    let bass = display.add("noot.synth", [200.0, 420.0]);
    display.run(Action::Select(Selected::Nothing));
    assert_eq!(display.count("Echo"), 0, "the echo is hidden: the box of the group stands for it");

    // The output of the bass is the dot in the middle of its right edge: right of and
    // below its M button, which is the lowest one on the floor.
    let lowest = display.all("M").into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    let output = lowest + vec2(45.0, 38.5);
    display.drag(output, where_the_echo_is);
    assert!(display.app.doc().links.is_empty(), "nothing is linked");

    // With the group kept open, the echo is on the floor and takes the link.
    display.run(Action::KeepOpen { id: group, keep: true });
    display.drag(output, where_the_echo_is);
    let links: Vec<(Id, Id)> = display.app.doc().links.iter().map(|link| (link.from, link.to)).collect();
    assert_eq!(links, [(bass, echo)]);
}

#[test]
fn the_name_of_a_group_is_dragged_to_move_everything_in_it() {
    let (mut display, kick, snare, _) = drums();
    let (name, kick_was, snare_was) =
        (on_the_floor(&display, "Drums"), display.place_of(kick), display.place_of(snare));
    display.drag(name, name + vec2(60.0, 40.0));
    assert_eq!(display.place_of(kick), kick_was + vec2(60.0, 40.0));
    assert_eq!(display.place_of(snare), snare_was + vec2(60.0, 40.0));

    display.click_on("Undo");
    assert_eq!(display.place_of(kick), kick_was, "the whole drag is one step");
}

#[test]
fn a_knob_chosen_in_the_panel_of_a_group_is_on_its_box_when_it_is_shut() {
    let (mut display, kick, _, group) = drums();
    assert!(display.shows("KNOBS ON THE OUTSIDE"));
    let name = display.app.descriptor("noot.synth").unwrap().params.as_slice()[0].name.as_str().to_string();
    // The first setting of the kick: its button is the one under the name of the kick.
    let kick_heading = display.all("Kick").into_iter().max_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    let button = display.all(&name).into_iter().filter(|at| at.y > kick_heading.y).min_by(|a, b| a.y.total_cmp(&b.y));
    display.click(button.unwrap());
    assert_eq!(display.app.doc().group(group).unwrap().shown, [noot_doc::ParamRef { module: kick, param: 0 }]);
    assert!(display.shows(&format!("- group - shows Kick {name} outside")));

    display.run(Action::Select(Selected::Nothing));
    assert!(display.shows(&name.to_uppercase()), "the knob is on the box of the group, under its name in capitals");
}

#[test]
fn the_panel_of_a_group_splits_it_out_in_the_song_and_takes_it_apart() {
    let (mut display, kick, _, group) = drums();
    display.click_on("Split out");
    assert!(display.app.doc().group(group).unwrap().split);
    display.click_on("One lane");
    assert!(!display.app.doc().group(group).unwrap().split);

    display.click_on("Ungroup");
    assert!(display.app.doc().groups.is_empty());
    assert_eq!(display.app.doc().module(kick).unwrap().group, None);
    assert!(!display.shows("- group - 2 modules"));
}

#[test]
fn the_panel_of_a_group_puts_it_into_another_group_and_takes_it_out() {
    let (mut display, ..) = drums();
    assert!(!display.shows("Into Drums"), "there is no other group");
    display.add("noot.synth", [200.0, 420.0]);
    display.run(Action::GroupSelected);
    display.run(Action::RenameGroup { id: display.app.doc().groups[1].id, name: "Tones".into() });
    let parent = |display: &Display| display.app.doc().groups[1].parent;
    assert!(!display.shows("Into Tones"), "not into itself");
    display.click_on("Into Drums");
    assert_eq!(parent(&display), Some(display.app.doc().groups[0].id));
    assert!(display.shows("In the group Drums"));
    display.click_on("Take out");
    assert_eq!(parent(&display), None);
}

#[test]
fn the_panel_of_a_module_puts_it_into_a_group_and_takes_it_out() {
    let (mut display, kick, ..) = drums();
    let bass = display.add("noot.synth", [200.0, 420.0]);
    // These are the last things in the panel, which is taller than the window.
    display.scroll(display.find("OSCILLATORS"), 1200.0);
    display.click_on("Into Drums");
    assert!(display.app.doc().module(bass).unwrap().group.is_some());
    assert!(display.shows("In the group Drums"));

    display.click_on("Take out");
    assert_eq!(display.app.doc().module(bass).unwrap().group, None);
    assert!(display.app.doc().module(kick).unwrap().group.is_some());
}

#[test]
fn a_link_to_a_module_in_a_shut_group_is_drawn_to_the_box_of_the_group() {
    let (mut display, kick, _, group) = drums();
    let (out, of_the_group) = (display.main_out(), display.app.doc().out_of(group).unwrap());
    display.run(Action::AddLink { from: kick, to: of_the_group });
    display.run(Action::AddLink { from: of_the_group, to: out });
    display.run(Action::Select(Selected::Nothing));
    // The link can still be clicked: its handle is half way between the right edge of the
    // box of the group and the left edge of the output, whose M button is the one to the right.
    // The box is where the kick is.
    let [x, y] = display.app.doc().module(kick).unwrap().pos;
    let to = display.all("M")[1] + vec2(45.0 - 164.0, 38.5);
    let from = to + (egui::pos2(x + 164.0, y) - display.place_of(out));
    display.click(from + (to - from) / 2.0);
    assert!(matches!(display.app.view.selected, Selected::Link(_)), "selected: {:?}", display.app.view.selected);
}

/// The dot in the middle of the right edge of the box of a module, where its output is:
/// right of and below its M button, which is the first one after its name.
fn output_of(display: &Display, name: &str) -> egui::Pos2 {
    let name = on_the_floor(display, name);
    let after = |m: &egui::Pos2| (m.y - name.y).abs() < 6.0 && m.x > name.x;
    let m = display.all("M").into_iter().filter(after).min_by(|a, b| a.x.total_cmp(&b.x)).expect("an M button");
    m + vec2(45.0, 38.5)
}

#[test]
fn the_output_of_an_open_group_is_a_connector_on_the_right_side_of_its_frame() {
    let (mut display, kick, _, group) = drums();
    display.run(Action::KeepOpen { id: group, keep: true });
    let out = display.app.doc().out_of(group).unwrap();
    assert!(display.all("Out").is_empty() && !display.shows("Group out"), "it is no box, and has no name");
    // The frame is 60 wider than the synths on the right, and the connector is in the middle
    // of that side: 70 under the output of the kick, which is the upper synth.
    let connector = output_of(&display, "Kick") + vec2(60.0, 70.0);
    display.rest_on(connector);
    assert!(display.shows("The output of the group. Drop a link on it, or drag from it to a module outside"));

    // A link from a module in the group is let go of on it, and a link to a module outside
    // is dragged from it.
    display.drag(output_of(&display, "Kick"), connector);
    display.drag(connector, on_the_floor(&display, "Main out"));
    let links: Vec<(Id, Id)> = display.app.doc().links.iter().map(|link| (link.from, link.to)).collect();
    assert_eq!(links, [(kick, out), (out, display.main_out())]);
    assert!(display.shows("3 modules - 2 links - 1 groups"), "it is not counted as a module");

    // A click on it selects the group.
    display.run(Action::Select(Selected::Module(kick)));
    display.click(connector);
    assert_eq!(display.app.view.selected, Selected::Group(group));
}

#[test]
fn the_frame_of_a_group_is_around_its_modules_and_not_around_its_output() {
    let (mut display, _, _, group) = drums();
    // The buttons of the frame are at its right end: a little to the right of the synths,
    // where there is room for the links to the connector, and no further.
    let frame_m = display.all("M").into_iter().min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    let right_of_the_synths = output_of(&display, "Kick").x;
    assert!(frame_m.x > right_of_the_synths && frame_m.x < right_of_the_synths + 60.0, "{frame_m:?}");

    // Shut, the box of the group stands for its output too.
    display.run(Action::Select(Selected::Nothing));
    assert!(!display.app.is_open(group) && display.shows("Group - 2 modules"));
}

// ---- The lane of a group in the song editor

/// Drums with a pattern called Groove for each synth, in the song editor. (Not Beat: the
/// snap setting has a button of that name.)
fn drums_in_the_song() -> (Display, Id, Id, Id) {
    let (mut display, kick, snare, group) = drums();
    for module in [kick, snare] {
        // Each plays patterns of its own, and not those of the group.
        display.run(Action::SetPlays { module, plays: Plays::Own });
        display.run(Action::AddPattern(module));
        display.run(Action::RenamePattern("Groove".into()));
    }
    display.run(Action::ShowTab(Tab::Song));
    (display, kick, snare, group)
}

fn blocks(display: &Display, module: Id) -> usize {
    display.app.doc().lanes.iter().find(|lane| lane.module == module).map_or(0, |lane| lane.blocks.len())
}

#[test]
fn a_group_has_one_lane_in_the_song_where_a_double_click_puts_a_block_for_all_its_modules() {
    let (mut display, kick, snare, group) = drums_in_the_song();
    assert!(display.shows("Drums") && display.shows("Group - 2 modules"));
    assert!(!display.shows("Kick") && !display.shows("Snare"), "its modules have no lanes of their own");

    // On the lane, to the right of its head.
    display.double_click(display.find("Drums") + vec2(300.0, 0.0));
    assert_eq!((blocks(&display, kick), blocks(&display, snare)), (1, 1));
    assert_eq!(display.app.group_blocks(group).len(), 1, "one block on the lane of the group");
    assert!(display.shows("Groove"));
}

#[test]
fn split_on_the_lane_of_a_group_gives_each_module_a_lane_and_join_gives_the_group_one_again() {
    let (mut display, .., group) = drums_in_the_song();
    display.click_on("Split");
    assert!(display.app.doc().group(group).unwrap().split);
    assert!(display.shows("Kick") && display.shows("Snare") && !display.shows("Group - 2 modules"));

    display.click(display.all("Join")[0]);
    assert!(!display.app.doc().group(group).unwrap().split);
    assert!(display.shows("Group - 2 modules"));
}

#[test]
fn the_panel_of_a_block_of_a_group_lists_the_combined_patterns_it_can_play() {
    let (mut display, kick, snare, group) = drums_in_the_song();
    // Only the kick has a part in Fill, which is the pattern in the editor.
    display.run(Action::AddPattern(kick));
    display.run(Action::RenamePattern("Fill".into()));
    display.run(Action::AddGroupBlock { group, start: 0 });
    assert_eq!((blocks(&display, kick), blocks(&display, snare)), (1, 0));
    assert!(display.shows("PLAYS") && display.shows("Drums, from bar 1.1"));

    display.click_on("Groove");
    assert_eq!((blocks(&display, kick), blocks(&display, snare)), (1, 1));
    assert_eq!(display.app.undo_label(), Some("Block plays Groove"));
}

#[test]
fn a_block_on_the_lane_of_a_group_is_dragged_with_the_blocks_of_all_its_modules() {
    let (mut display, kick, snare, group) = drums_in_the_song();
    display.run(Action::AddGroupBlock { group, start: 0 });
    // The name on the block is to the left of the copies of it in the panel.
    let name = display.all("Groove").into_iter().min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    display.drag(name + vec2(40.0, 20.0), name + vec2(240.0, 20.0));
    let start = |module: Id| display.app.doc().lanes.iter().find(|lane| lane.module == module).unwrap().blocks[0].start;
    assert!(start(kick) > 0, "the block has moved");
    assert_eq!(start(kick), start(snare));
}

#[test]
fn the_panel_of_a_group_saves_it_and_the_browser_then_lists_it_under_groups() {
    let (mut display, ..) = drums();
    display.click(display.beside("Ungroup", "Save"));
    display.app.wait();
    assert!(display.folder.join("config/groups/Drums.nootgroup").exists(), "{}", display.app.status);

    display.click_on("Browser");
    display.app.wait();
    display.settle();
    display.click_on("Groups");
    assert_eq!(display.app.browser_items().iter().map(|item| item.name.as_str()).collect::<Vec<_>>(), ["Drums"]);
    assert!(display.shows("2 modules"), "what is in it is said beside its name");
}

// ---- The parts of a combined pattern in the pattern editor

/// Drums with a pattern called Groove for each synth: four rows to the beat for the kick,
/// which is in the pattern editor, and two for the snare.
fn drums_in_the_pattern_editor() -> (Display, Id, Id) {
    let (mut display, kick, snare, _) = drums();
    for (module, per_beat) in [(snare, 2), (kick, 4)] {
        display.run(Action::SetPlays { module, plays: Plays::Own });
        display.run(Action::AddPattern(module));
        display.run(Action::RenamePattern("Groove".into()));
        display.run(Action::SetRowsPerBeat(per_beat));
    }
    display.run(Action::ShowTab(Tab::Pattern));
    (display, kick, snare)
}

/// Where a row number is in the pattern in the editor, which is on the left, and in the
/// part beside it.
fn row_numbers(display: &Display, number: &str) -> (egui::Pos2, egui::Pos2) {
    let by_x = |a: &egui::Pos2, b: &egui::Pos2| a.x.total_cmp(&b.x);
    let all = display.all(number);
    (*all.iter().min_by(|a, b| by_x(a, b)).unwrap(), *all.iter().max_by(|a, b| by_x(a, b)).unwrap())
}

#[test]
fn the_parts_of_a_combined_pattern_stand_side_by_side_with_their_beats_lined_up() {
    let (display, ..) = drums_in_the_pattern_editor();
    assert!(display.shows("Snare") && display.shows("2 rows / beat"));
    // The second beat starts on row 04 of the kick and on row 02 of the snare.
    let (kick, _) = row_numbers(&display, "04");
    let (_, snare) = row_numbers(&display, "02");
    assert!(snare.x > kick.x + 200.0, "the snare is beside the kick");
    assert!((kick.y - snare.y).abs() < 1.0, "kick row 04 at {}, snare row 02 at {}", kick.y, snare.y);
    let (kick, _) = row_numbers(&display, "12");
    let (_, snare) = row_numbers(&display, "06");
    assert!((kick.y - snare.y).abs() < 1.0);
}

#[test]
fn a_click_in_the_part_beside_the_editor_puts_the_cursor_there() {
    let (mut display, kick, snare) = drums_in_the_pattern_editor();
    let (_, row) = row_numbers(&display, "03");
    display.click(row + vec2(30.0, 0.0));
    let pattern = display.app.pattern().unwrap();
    assert_eq!((pattern.module, display.app.view.cursor.row, display.app.view.cursor.track), (snare, 3, 0));
    // Now the kick is the one beside it.
    assert!(display.shows("Kick") && display.shows("4 rows / beat"));
    let _ = kick;
}

#[test]
fn the_plus_of_a_group_in_the_list_makes_a_combined_pattern() {
    let (mut display, kick, snare) = drums_in_the_pattern_editor();
    assert!(display.shows("DRUMS - GROUP"));
    display.click(display.beside("DRUMS - GROUP", "+"));
    let named = |module: Id| display.app.doc().patterns.iter().any(|p| p.module == module && p.name == "Pattern 1");
    assert!(named(kick) && named(snare));
}

// ---- Whose part a module plays

/// Where the button is that says whose part this module plays, in the panel of its group: to
/// the right of the name of the module.
fn plays_of(display: &Display, module: &str) -> egui::Pos2 {
    let name = *display.all(module).last().unwrap();
    let mut says = ["Drums", "Itself", "Nothing", "Kick", "Snare"].into_iter().flat_map(|text| display.all(text));
    says.rfind(|at| (at.y - name.y).abs() < 6.0 && at.x > name.x + 60.0).expect("a button beside the name")
}

fn plays(display: &Display, module: Id) -> Plays {
    display.app.doc().module(module).unwrap().plays
}

#[test]
fn the_panel_of_a_group_lists_whose_part_each_module_plays_and_has_a_menu_to_change_it() {
    let (mut display, kick, snare, group) = drums();
    assert!(display.shows("WHO PLAYS WHAT") && display.shows("KEYS PLAY") && display.shows("Drums, octave 4"));
    assert_eq!((plays(&display, kick), plays(&display, snare)), (Plays::Part(group), Plays::Part(group)));

    display.click(plays_of(&display, "Snare"));
    assert!(display.shows("SNARE PLAYS THE PART OF"), "the menu is open");
    assert!(display.shows("its own patterns") && display.shows("the group it is in"));
    display.click_on("its own patterns");
    assert_eq!((plays(&display, kick), plays(&display, snare)), (Plays::Part(group), Plays::Own));

    display.click(plays_of(&display, "Snare"));
    display.click_on("only its note links");
    assert_eq!(plays(&display, snare), Plays::Nothing);

    display.click_on("All play this group");
    assert_eq!(plays(&display, snare), Plays::Part(group));
}

#[test]
fn a_group_with_no_module_that_takes_notes_has_no_list_of_who_plays_what() {
    let mut display = Display::new();
    display.add("noot.delay", [200.0, 260.0]);
    display.run(Action::GroupSelected);
    assert!(display.shows("IN THE SONG") && display.shows("KNOBS ON THE OUTSIDE"));
    assert!(!display.shows("WHO PLAYS WHAT"));
}

#[test]
fn the_panel_and_the_box_of_a_module_say_whose_part_it_plays() {
    let (mut display, kick, snare) = two_synths();
    display.click_on("Snare");
    assert!(display.shows("PLAYS THE PART OF") && display.shows("Itself"));
    display.click_on("Itself");
    // Kick is in the menu, and on the floor.
    let in_the_menu = *display.all("Kick").last().unwrap();
    display.click(in_the_menu);
    assert_eq!(plays(&display, snare), Plays::Part(kick));
    assert!(display.shows("Plays Kick"), "at the foot of the box of Snare");
    // The keys play both, and so they are said to play Kick.
    assert!(display.shows("Kick, octave 4"));
}

#[test]
fn a_group_that_plays_as_one_is_one_thing_in_the_pattern_list_and_in_the_song() {
    let (mut display, kick, _, group) = drums();
    display.run(Action::ShowTab(Tab::Song));
    display.double_click(display.find("Drums") + vec2(300.0, 0.0));
    assert_eq!((display.app.group_blocks(group).len(), display.app.doc().patterns.len()), (1, 1));

    display.run(Action::ShowTab(Tab::Pattern));
    assert!(display.shows("DRUMS - GROUP") && display.shows("Pattern 1"));
    assert!(!display.shows("KICK") && !display.shows("SNARE"), "neither has patterns that play");
    assert!(!display.shows("OUT"), "and the output of the group is not in the list");
    display.click(display.beside("DRUMS - GROUP", "+"));
    let made = display.app.pattern().unwrap();
    assert_eq!((made.name.as_str(), made.module), ("Pattern 2", group), "+ makes another one for the group");

    // A module that plays its own part is listed again, and split out it has a lane beside
    // that of the group.
    display.run(Action::SetPlays { module: kick, plays: Plays::Own });
    assert!(display.shows("KICK") && !display.shows("SNARE"));
    display.run(Action::ShowTab(Tab::Song));
    display.click_on("Split");
    assert!(display.shows("Drums") && display.shows("The part of the group"));
    assert!(display.shows("Kick") && !display.shows("Snare"));
    assert!(!display.shows("Out"), "the output of the group has no lane");
    display.click_on("Join");
    assert!(display.shows("Group - 2 modules") && !display.shows("Kick"));
}

#[test]
fn a_right_click_on_a_pattern_in_the_list_copies_or_moves_it_to_another_part() {
    let (mut display, kick, snare) = two_synths();
    display.run(Action::AddPattern(kick));
    display.run(Action::RenamePattern("Groove".into()));
    display.run(Action::ShowTab(Tab::Pattern));
    let in_the_list = |display: &Display| {
        display.all("Groove").into_iter().min_by(|a, b| a.x.total_cmp(&b.x)).expect("it is in the list")
    };
    display.right_click(in_the_list(&display));
    assert!(display.shows("COPY GROOVE TO") && display.shows("MOVE GROOVE TO"));
    // Snare is in the menu twice: to copy to, and under it to move to.
    let choices = display.all("Snare");
    assert_eq!(choices.len(), 2);
    display.click(choices[0]);
    let of = |display: &Display| display.app.doc().patterns.iter().map(|p| p.module).collect::<Vec<Id>>();
    assert_eq!(of(&display), [kick, snare], "a copy");
    display.run(Action::Undo);

    display.right_click(in_the_list(&display));
    let choices = display.all("Snare");
    display.click(choices[1]);
    assert_eq!(of(&display), [snare], "moved");
}

// ---- The group as a whole

#[test]
fn the_panel_of_a_group_has_its_volume_its_pan_and_its_mute_solo_and_bypass() {
    let (mut display, _, _, group) = drums();
    let of = |display: &Display| display.app.doc().group(group).unwrap().clone();
    assert!(display.shows("THE GROUP AS A WHOLE"));
    let volume = display.find("VOLUME") - vec2(0.0, 25.0);
    display.drag(volume, volume + vec2(0.0, 30.0));
    assert!(of(&display).volume < -1.0, "dragged down: {} dB", of(&display).volume);
    let pan = display.find("PAN") - vec2(0.0, 25.0);
    display.drag(pan, pan - vec2(0.0, 30.0));
    assert!(of(&display).pan > 0.1, "dragged up is to the right: {}", of(&display).pan);
    display.click_on("Mute");
    display.click_on("Solo");
    display.click_on("Bypass");
    assert!(of(&display).mute && of(&display).solo && of(&display).bypass);
}

#[test]
fn the_box_of_a_shut_group_has_the_letters_that_mute_solo_and_bypass_it() {
    let (mut display, _, _, group) = drums();
    display.run(Action::Select(Selected::Nothing));
    for letter in ["M", "S", "B"] {
        display.click(display.all(letter)[0]);
    }
    let of = display.app.doc().group(group).unwrap();
    assert!(of.mute && of.solo && of.bypass);
    assert_eq!(display.app.view.selected, Selected::Nothing, "a button does not open the group");
}

#[test]
fn the_mixer_has_a_strip_for_a_group() {
    let (mut display, kick, _, group) = drums();
    display.run(Action::AddLink { from: kick, to: display.main_out() });
    display.run(Action::ShowMixer(true));
    display.run(Action::Select(Selected::Nothing));
    assert!(display.shows("Drums") && display.shows("Group"));
    assert_eq!(display.count("LINKS TO"), 4, "two synths, the group and the output");
    display.click(display.find("Group"));
    assert_eq!(display.app.view.selected, Selected::Group(group));
    // The strip of the group is the third from the left.
    let fader = display.all("0")[2] + vec2(31.0, 0.0);
    display.drag(fader, fader + vec2(0.0, 40.0));
    assert!(display.app.doc().group(group).unwrap().volume < -1.0);
}

#[test]
fn the_panel_puts_the_patterns_of_a_group_together_and_the_tracks_say_who_plays_them() {
    let (mut display, kick, snare) = two_synths();
    for module in [kick, snare] {
        display.run(Action::AddPattern(module));
        display.run(Action::EnterNote(0));
    }
    display.run(Action::Select(Selected::Module(kick)));
    display.run(Action::SelectAlso(snare));
    display.run(Action::GroupSelected);
    display.click_on("Put their patterns together");
    assert_eq!(display.app.doc().patterns.len(), 1);
    assert_eq!(display.app.doc().patterns[0].tracks.len(), 2);

    display.run(Action::ShowTab(Tab::Pattern));
    assert!(display.shows("WHO PLAYS EACH TRACK"));
    // The name is in the head of the track, and on the button in the panel.
    assert_eq!((display.count("Kick"), display.count("Snare")), (2, 2));
    display.click(*display.all("Kick").last().unwrap());
    assert!(display.shows("TRACK 1 IS PLAYED BY"));
    display.click_on("every module of the part");
    let players = |display: &Display| -> Vec<Option<Id>> {
        display.app.doc().patterns[0].tracks.iter().map(|track| track.player).collect()
    };
    assert_eq!(players(&display), [None, Some(snare)]);
}

#[test]
fn the_automation_tracks_of_the_modules_of_a_group_are_under_the_lane_of_the_group() {
    let (mut display, _, snare, _) = drums_in_the_song();
    display.run(Action::AddAutomation { module: snare, param: noot_modules::synth::MIX });
    let (lane, track) = (display.find("Group - 2 modules").y, display.find("Snare mix").y);
    assert!(track > lane && track < lane + 60.0, "{lane} {track}");

    // Split out, the track is under the lane of its own module: after the lane of the snare.
    display.click_on("Split");
    let lanes = |name: &str| display.all(name).iter().map(|at| at.y).fold(f32::MIN, f32::max);
    assert!(lanes("Snare mix") > lanes("Snare") && lanes("Snare") > lanes("Kick"));
}
