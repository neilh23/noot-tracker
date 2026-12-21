//! Groups of modules: making them, taking them apart, and what they show on the outside.

mod common;

use common::*;
use noot_app::{Action, Cursor, Flag, GROUP_OUT, Selected, Tab};
use noot_doc::{Id, LinkKind, ParamRef, Plays};

/// Two sines wired to the output.
fn two_sines() -> (Studio, Id, Id) {
    let mut studio = Studio::new();
    let (first, second) = (studio.add_wired("noot.sine"), studio.add_wired("noot.sine"));
    (studio, first, second)
}

/// The two sines in a group, which is selected. Each plays patterns of its own.
fn grouped() -> (Studio, Id, Id, Id) {
    let (mut studio, first, second) = two_sines();
    studio.run(Action::Select(Selected::Module(first)));
    studio.run(Action::SelectAlso(second));
    studio.run(Action::GroupSelected);
    let Selected::Group(group) = studio.app.view.selected else { panic!("no group is selected") };
    for module in [first, second] {
        studio.run(Action::SetPlays { module, plays: Plays::Own });
    }
    (studio, first, second, group)
}

fn inside(studio: &Studio, group: Id) -> Vec<Id> {
    studio.app.doc().members(group).map(|module| module.id).collect()
}

#[test]
fn ctrl_g_makes_a_group_of_the_modules_that_are_selected() {
    let (mut studio, first, second) = two_sines();
    studio.run(Action::Select(Selected::Nothing));
    studio.keys(&["Ctrl+G"]);
    assert_eq!(studio.app.status, "Select what goes into the group first: Shift and a click picks one more");

    studio.run(Action::Select(Selected::Module(first)));
    studio.run(Action::SelectAlso(second));
    assert_eq!(studio.app.picked(), [first, second]);
    studio.keys(&["Ctrl+G"]);
    let Selected::Group(group) = studio.app.view.selected else { panic!("the new group is not selected") };
    let made = studio.app.doc().group(group).unwrap();
    assert_eq!((made.name.as_str(), made.kept_open, made.split), ("Group 1", false, false));
    assert_eq!(inside(&studio, group), [first, second]);
    assert_eq!(studio.app.status, "Group 1 holds 2 modules, and its patterns play 2 of them as one");
    assert_eq!(studio.app.undo_label(), Some("Make Group 1"));
    assert!(studio.app.view.also.is_empty());
}

#[test]
fn a_module_that_is_picked_a_second_time_is_let_go_of() {
    let (mut studio, first, second) = two_sines();
    studio.run(Action::Select(Selected::Nothing));
    studio.run(Action::SelectAlso(first));
    assert_eq!(studio.app.view.selected, Selected::Module(first), "with nothing selected it is the selection");
    studio.run(Action::SelectAlso(second));
    studio.run(Action::SelectAlso(second));
    assert_eq!(studio.app.picked(), [first]);

    // A plain selection lets go of the rest.
    studio.run(Action::SelectAlso(second));
    studio.run(Action::Select(Selected::Module(second)));
    assert_eq!(studio.app.picked(), [second]);
}

#[test]
fn a_group_is_one_box_unless_it_or_something_in_it_is_selected() {
    // The two sines and a filter in the group, and a delay outside it that its output goes to.
    let (mut studio, first, second, group) = grouped();
    let (filter, delay) = (studio.add("noot.filter"), studio.add_wired("noot.delay"));
    studio.run(Action::PutInGroup { id: filter, group: Some(group) });
    let out = studio.out_of(group);
    studio.run(Action::AddLink { from: first, to: filter });
    studio.run(Action::AddLink { from: filter, to: out });
    studio.run(Action::AddLink { from: out, to: delay });
    let link = |studio: &Studio, from: Id, to: Id| {
        Selected::Link(studio.app.doc().links.iter().find(|l| (l.from, l.to) == (from, to)).unwrap().id)
    };
    let (inside_it, out_of_it) = (link(&studio, first, filter), link(&studio, out, delay));
    let to_its_output = link(&studio, filter, out);

    // Open, each module in it is on the floor. Shut, the box of the group stands for them.
    let cases = [
        (Selected::Group(group), true, "the group is selected"),
        (Selected::Module(second), true, "a module in it is selected"),
        (inside_it, true, "a link between two modules in it is selected"),
        (to_its_output, true, "a link to its output is selected"),
        (Selected::Module(out), true, "its output is selected"),
        (Selected::Module(delay), false, "a module outside it is selected"),
        (out_of_it, false, "a link that goes out of it is selected"),
        (Selected::Nothing, false, "nothing is selected"),
    ];
    for (selected, open, when) in cases {
        studio.run(Action::Select(selected));
        assert_eq!(studio.app.is_open(group), open, "{when}");
        assert_eq!(studio.app.shut_around(first), (!open).then_some(group), "{when}");
        assert_eq!(studio.app.shut_around(delay), None, "the delay is in no group");
    }

    // One more module picked with Shift counts as well.
    studio.run(Action::Select(Selected::Module(delay)));
    studio.run(Action::SelectAlso(first));
    assert!(studio.app.is_open(group));
}

#[test]
fn a_group_inside_a_group_opens_only_when_something_in_it_is_selected() {
    let (mut studio, first, _, inner) = grouped();
    let delay = studio.add("noot.delay");
    studio.run(Action::Select(Selected::Group(inner)));
    studio.run(Action::SelectAlso(delay));
    studio.run(Action::GroupSelected);
    let Selected::Group(outer) = studio.app.view.selected else { panic!("the new group is not selected") };

    studio.run(Action::Select(Selected::Nothing));
    assert_eq!(studio.app.shut_around(first), Some(outer), "the outermost box stands for it");
    studio.run(Action::Select(Selected::Module(delay)));
    assert!(studio.app.is_open(outer) && !studio.app.is_open(inner));
    assert_eq!(studio.app.shut_around(first), Some(inner), "the outer group is open: the inner one is a box in it");
    studio.run(Action::Select(Selected::Module(first)));
    assert!(studio.app.is_open(outer) && studio.app.is_open(inner));
}

#[test]
fn enter_keeps_the_selected_group_open_and_lets_it_shut_again() {
    let (mut studio, .., group) = grouped();
    studio.keys(&["Enter"]);
    assert!(studio.app.doc().group(group).unwrap().kept_open);
    assert_eq!(studio.app.status, "Group 1 stays open, whatever is selected");
    assert_eq!(studio.app.undo_label(), Some("Keep Group 1 open"));
    studio.run(Action::Select(Selected::Nothing));
    assert!(studio.app.is_open(group), "kept open, it is open with nothing selected");

    studio.run(Action::Select(Selected::Group(group)));
    studio.keys(&["Enter"]);
    assert!(!studio.app.doc().group(group).unwrap().kept_open);
    assert_eq!(studio.app.undo_label(), Some("Let Group 1 shut"));
    studio.run(Action::Select(Selected::Nothing));
    assert!(!studio.app.is_open(group));
}

#[test]
fn a_group_inside_a_group_is_made_by_grouping_a_group_with_a_module() {
    let (mut studio, first, _, inner) = grouped();
    let delay = studio.add("noot.delay");
    studio.run(Action::Select(Selected::Group(inner)));
    studio.run(Action::SelectAlso(delay));
    studio.keys(&["Ctrl+G"]);
    let Selected::Group(outer) = studio.app.view.selected else { panic!("the new group is not selected") };
    assert_eq!(studio.app.doc().group(inner).unwrap().parent, Some(outer));
    assert_eq!(studio.app.doc().groups_of(first), [inner, outer]);
    assert_eq!(inside(&studio, outer).len(), 3);

    // A module of the inner group cannot be grouped with one outside it.
    studio.run(Action::Select(Selected::Module(first)));
    studio.run(Action::SelectAlso(delay));
    studio.keys(&["Ctrl+G"]);
    assert_eq!(studio.app.status, "what goes into a group must be in the same group to start with");
}

#[test]
fn ctrl_shift_g_takes_the_selected_group_apart_and_leaves_its_modules() {
    let (mut studio, first, second, group) = grouped();
    studio.keys(&["Ctrl+Shift+G"]);
    assert!(studio.app.doc().group(group).is_none());
    assert_eq!(studio.app.doc().module(first).unwrap().group, None);
    assert!(studio.app.doc().module(second).is_some());
    assert_eq!(studio.app.view.selected, Selected::Nothing);
    assert_eq!(studio.app.status, "Group 1 is no longer a group: its modules are as they were");

    studio.keys(&["Ctrl+Shift+G"]);
    assert_eq!(studio.app.status, "Select a group to take apart");
}

#[test]
fn a_group_moves_with_everything_in_it_as_one_step() {
    let (mut studio, first, second, group) = grouped();
    let place = |studio: &Studio, module: Id| studio.app.doc().module(module).unwrap().pos;
    let (was_first, was_second, was_box) =
        (place(&studio, first), place(&studio, second), studio.app.doc().group(group).unwrap().pos);
    studio.run(Action::MoveGroup { id: group, by: [10.0, 0.0], done: false });
    studio.run(Action::MoveGroup { id: group, by: [20.0, 5.0], done: true });
    assert_eq!(place(&studio, first), [was_first[0] + 30.0, was_first[1] + 5.0]);
    assert_eq!(place(&studio, second), [was_second[0] + 30.0, was_second[1] + 5.0]);
    assert_eq!(studio.app.doc().group(group).unwrap().pos, [was_box[0] + 30.0, was_box[1] + 5.0]);

    studio.run(Action::Undo);
    assert_eq!((place(&studio, first), place(&studio, second)), (was_first, was_second));
}

#[test]
fn a_group_shows_the_knobs_that_are_chosen_for_its_outside() {
    let (mut studio, first, second, group) = grouped();
    let (pitch, level) = (ParamRef { module: first, param: 0 }, ParamRef { module: second, param: 1 });
    studio.run(Action::ShowOutside { group, param: pitch, show: true });
    studio.run(Action::ShowOutside { group, param: level, show: true });
    studio.run(Action::ShowOutside { group, param: pitch, show: true });
    assert_eq!(studio.app.doc().group(group).unwrap().shown, [level, pitch], "each one once");

    studio.run(Action::ShowOutside { group, param: level, show: false });
    assert_eq!(studio.app.doc().group(group).unwrap().shown, [pitch]);
}

#[test]
fn a_module_is_put_into_a_group_and_taken_out_of_it() {
    let (mut studio, first, second, group) = grouped();
    let delay = studio.add("noot.delay");
    studio.run(Action::PutInGroup { id: delay, group: Some(group) });
    assert_eq!(inside(&studio, group), [first, second, delay]);
    assert_eq!(studio.app.undo_label(), Some("Put Delay into Group 1"));

    studio.run(Action::PutInGroup { id: delay, group: None });
    assert_eq!(inside(&studio, group), [first, second]);
}

#[test]
fn a_group_is_put_into_another_group_and_taken_out_of_it() {
    let (mut studio, _, _, group) = grouped();
    let delay = studio.add("noot.delay");
    studio.run(Action::GroupSelected);
    let outer = studio.app.doc().module(delay).unwrap().group.unwrap();
    studio.run(Action::PutInGroup { id: group, group: Some(outer) });
    assert_eq!(studio.app.doc().group(group).unwrap().parent, Some(outer));
    assert_eq!(studio.app.undo_label(), Some("Put Group 1 into Group 2"));
    studio.run(Action::PutInGroup { id: outer, group: Some(group) });
    assert!(studio.app.status.contains("a group cannot go into itself"), "{}", studio.app.status);

    studio.run(Action::PutInGroup { id: group, group: None });
    assert_eq!(studio.app.doc().group(group).unwrap().parent, None);
    assert_eq!(studio.app.undo_label(), Some("Take Group 1 out of its group"));
}

#[test]
fn a_group_has_one_lane_in_the_song_or_is_split_out() {
    let (mut studio, first, _, group) = grouped();
    assert_eq!(studio.app.doc().lane_group(first), Some(group));
    studio.run(Action::SplitGroup { id: group, split: true });
    assert_eq!(studio.app.doc().lane_group(first), None);
    assert_eq!(studio.app.status, "Group 1: each module inside has a lane of its own in the song");
    studio.run(Action::SplitGroup { id: group, split: false });
    assert_eq!(studio.app.status, "Group 1 has one lane in the song");
}

#[test]
fn deleting_a_group_deletes_the_modules_in_it_and_undo_brings_them_back() {
    let (mut studio, first, second, group) = grouped();
    studio.run(Action::RenameGroup { id: group, name: "Tones".into() });
    studio.keys(&["Delete"]);
    assert!(studio.app.doc().groups.is_empty());
    assert!(studio.app.doc().module(first).is_none() && studio.app.doc().module(second).is_none());
    assert_eq!(studio.app.undo_label(), Some("Delete Tones and its 2 modules"));

    studio.run(Action::Undo);
    assert_eq!(inside(&studio, group), [first, second]);
}

// ---- The one lane of a group in the song

const BAR: noot_core::Tick = 4 * noot_core::TICKS_PER_BEAT;

/// The two sines in a group, each with a pattern called Beat: one bar long for the first sine
/// and two bars long for the second.
fn with_a_beat() -> (Studio, Id, Id, Id) {
    let (mut studio, first, second, group) = grouped();
    for (module, rows) in [(first, 16), (second, 32)] {
        studio.run(Action::AddPattern(module));
        studio.run(Action::RenamePattern("Beat".into()));
        studio.run(Action::SetRows(rows));
    }
    (studio, first, second, group)
}

/// Beat on the lane of the group, from the start of the song. Returns the block that is selected.
fn with_a_block() -> (Studio, Id, Id, Id, Id) {
    let (mut studio, first, second, group) = with_a_beat();
    studio.run(Action::AddGroupBlock { group, start: 0 });
    let Selected::Block(block) = studio.app.view.selected else { panic!("no block is selected") };
    (studio, first, second, group, block)
}

/// Where the blocks of a module are in the song, in bars: (start, length).
fn bars(studio: &Studio, module: Id) -> Vec<(noot_core::Tick, noot_core::Tick)> {
    let lane = studio.app.doc().lanes.iter().find(|lane| lane.module == module);
    lane.map_or(Vec::new(), |lane| lane.blocks.iter().map(|b| (b.start / BAR, b.length / BAR)).collect())
}

/// The name of the pattern each block of a module plays.
fn playing(studio: &Studio, module: Id) -> Vec<String> {
    let doc = studio.app.doc();
    let lane = doc.lanes.iter().find(|lane| lane.module == module);
    lane.map_or(Vec::new(), |lane| lane.blocks.iter().map(|b| doc.pattern(b.pattern).unwrap().name.clone()).collect())
}

#[test]
fn the_patterns_of_a_group_that_share_a_name_are_one_combined_pattern() {
    let (mut studio, first, _, group) = with_a_beat();
    studio.run(Action::AddPattern(first));
    studio.run(Action::RenamePattern("Fill".into()));
    assert_eq!(studio.app.combined(group), ["Beat", "Fill"]);
    assert_eq!((studio.app.parts(group, "Beat").len(), studio.app.parts(group, "Fill").len()), (2, 1));
}

#[test]
fn a_block_on_the_lane_of_a_group_is_a_block_for_each_part_as_long_as_the_longest() {
    let (studio, first, second, group, block) = with_a_block();
    assert_eq!((bars(&studio, first), bars(&studio, second)), (vec![(0, 2)], vec![(0, 2)]));
    assert_eq!(studio.app.undo_label(), Some("Add a block of Beat"));
    // The lane of the group shows them as one block, named as the combined pattern is.
    assert_eq!(studio.app.group_blocks(group).len(), 1);
    assert_eq!((studio.app.partners(block).len(), studio.app.group_block_name(block)), (2, "Beat".into()));
}

#[test]
fn a_group_with_no_pattern_yet_gets_one_for_each_module_that_makes_sound() {
    let (mut studio, first, second, group) = grouped();
    let delay = studio.add("noot.delay");
    studio.run(Action::PutInGroup { id: delay, group: Some(group) });
    studio.run(Action::AddGroupBlock { group, start: BAR });
    assert_eq!(
        (bars(&studio, first), bars(&studio, second), bars(&studio, delay)),
        (vec![(1, 4)], vec![(1, 4)], vec![])
    );
    assert_eq!(studio.app.combined(group), ["Pattern 1"]);
}

#[test]
fn what_is_done_to_a_block_on_the_lane_of_a_group_is_done_for_every_module() {
    let (mut studio, first, second, _, block) = with_a_block();
    let both = |studio: &Studio| {
        assert_eq!(bars(studio, first), bars(studio, second));
        bars(studio, first)
    };
    studio.run(Action::MoveBlock { id: block, start: 4 * BAR, done: true });
    assert_eq!(both(&studio), [(4, 2)]);
    studio.run(Action::ResizeBlock { id: block, length: 4 * BAR, done: true });
    assert_eq!(both(&studio), [(4, 4)]);
    studio.run(Action::TrimBlock { id: block, start: 5 * BAR, done: true });
    assert_eq!(both(&studio), [(5, 3)]);
    // Each part is a bar into itself. The one that is a bar long sounds as it does from its
    // start, and has counted one time round, as a block that is cut does.
    let offset = |module: Id| studio.app.doc().lanes.iter().find(|l| l.module == module).unwrap().blocks[0].offset;
    assert_eq!((offset(first), offset(second)), (BAR, BAR));

    studio.run(Action::CopyBlock { id: block, start: 0 });
    assert_eq!(both(&studio), [(0, 3), (5, 3)]);
    assert_eq!(studio.app.undo_label(), Some("Copy block"));
    studio.run(Action::Select(Selected::Block(block)));
    studio.keys(&["F4", "Delete"]);
    assert_eq!(both(&studio), [(0, 3)]);
}

#[test]
fn split_out_each_module_of_the_group_has_blocks_of_its_own() {
    let (mut studio, first, second, group, block) = with_a_block();
    studio.run(Action::SplitGroup { id: group, split: true });
    assert_eq!(studio.app.partners(block), [block]);
    studio.run(Action::MoveBlock { id: block, start: 4 * BAR, done: true });
    assert_eq!((bars(&studio, first), bars(&studio, second)), (vec![(4, 2)], vec![(0, 2)]));

    // With one lane again, the blocks that no longer start together are two blocks on it.
    studio.run(Action::SplitGroup { id: group, split: false });
    assert_eq!(studio.app.group_blocks(group).len(), 2);
    assert_eq!(studio.app.partners(block), [block]);
}

#[test]
fn a_block_of_a_group_is_given_another_combined_pattern() {
    let (mut studio, first, second, _, block) = with_a_block();
    studio.run(Action::AddPattern(first));
    studio.run(Action::RenamePattern("Fill".into()));
    // Only the first sine has a part in Fill: the second plays nothing there.
    studio.run(Action::SetGroupBlockPattern { id: block, name: "Fill".into() });
    assert_eq!((playing(&studio, first), playing(&studio, second)), (vec!["Fill".to_string()], vec![]));
    assert_eq!(studio.app.undo_label(), Some("Block plays Fill"));

    let Selected::Block(block) = studio.app.view.selected else { panic!("no block is selected") };
    studio.run(Action::SetGroupBlockPattern { id: block, name: "Beat".into() });
    assert_eq!(
        (playing(&studio, first), playing(&studio, second)),
        (vec!["Beat".to_string()], vec!["Beat".to_string()])
    );
    assert_eq!(bars(&studio, second), [(0, 2)], "where the block is, and as long");
}

#[test]
fn a_block_of_a_group_is_made_unique_as_a_new_combined_pattern() {
    let (mut studio, first, second, group, block) = with_a_block();
    studio.run(Action::CopyBlock { id: block, start: 4 * BAR });
    studio.run(Action::MakeUnique);
    assert_eq!(studio.app.combined(group), ["Beat", "Beat 2"]);
    assert_eq!(playing(&studio, first), ["Beat", "Beat 2"]);
    assert_eq!(playing(&studio, second), ["Beat", "Beat 2"]);
}

#[test]
fn the_variation_order_of_a_block_of_a_group_is_that_of_every_module() {
    let (mut studio, first, second, _, block) = with_a_block();
    // The first sine has a variation of Beat, the second has none: it plays its original.
    let beat = studio.app.doc().patterns.iter().find(|p| p.module == first).unwrap().id;
    studio.run(Action::SelectPattern(beat));
    studio.run(Action::AddVariationHere);
    studio.run(Action::SetBlockOrder { id: block, order: "1 2".into() });
    let order = |module: Id| {
        let lane = studio.app.doc().lanes.iter().find(|lane| lane.module == module).unwrap();
        lane.blocks[0].order().to_vec()
    };
    assert_eq!((order(first), order(second)), (vec![1, 2], vec![1, 2]));
}

// ---- The parts of a combined pattern side by side in the pattern editor

fn beat_of(studio: &Studio, module: Id) -> Id {
    let of_module = |p: &&std::sync::Arc<noot_doc::Pattern>| p.module == module && p.name == "Beat" && p.base.is_none();
    studio.app.doc().patterns.iter().find(of_module).unwrap().id
}

#[test]
fn the_pattern_editor_shows_the_parts_of_a_combined_pattern_side_by_side() {
    let (mut studio, first, second, group) = with_a_beat();
    let parts = [beat_of(&studio, first), beat_of(&studio, second)];
    assert_eq!(studio.app.side_by_side(), parts, "in the order of their modules");

    // A pattern that only one module of the group has stands alone.
    studio.run(Action::AddPattern(first));
    assert!(studio.app.side_by_side().is_empty());
    // So does every pattern of a group that is split out.
    studio.run(Action::SelectPattern(parts[0]));
    assert_eq!(studio.app.side_by_side(), parts);
    studio.run(Action::SplitGroup { id: group, split: true });
    assert!(studio.app.side_by_side().is_empty());
}

#[test]
fn the_cursor_walks_past_the_last_track_of_a_part_into_the_part_beside_it_at_the_same_time() {
    let (mut studio, first, second, _) = with_a_beat();
    // The second part has two rows to the beat where the first has four.
    studio.run(Action::SetRowsPerBeat(2));
    let (one, two) = (beat_of(&studio, first), beat_of(&studio, second));
    studio.run(Action::SelectPattern(one));
    studio.run(Action::ShowTab(Tab::Pattern));
    let last = studio.app.pattern().unwrap().tracks.len() - 1;
    studio.run(Action::SetCursor { cursor: Cursor { row: 8, track: last, part: 0 }, select: false });

    studio.keys(&["Tab"]);
    assert_eq!(studio.app.view.pattern, Some(two));
    assert_eq!(studio.app.view.cursor, Cursor { row: 4, track: 0, part: 0 }, "two beats in, on its first track");
    studio.keys(&["Shift+Tab"]);
    assert_eq!(studio.app.view.pattern, Some(one));
    assert_eq!(studio.app.view.cursor, Cursor { row: 8, track: last, part: 0 }, "and back, on its last track");

    // Before the first part there is nothing.
    studio.run(Action::SetCursor { cursor: Cursor { row: 8, track: 0, part: 0 }, select: false });
    studio.keys(&["Shift+Tab"]);
    assert_eq!((studio.app.view.pattern, studio.app.view.cursor.track), (Some(one), 0));
}

#[test]
fn a_new_combined_pattern_has_a_part_for_each_module_that_makes_sound_and_one_name() {
    let (mut studio, _, _, group) = with_a_beat();
    studio.run(Action::AddGroupPattern(group));
    assert_eq!(studio.app.combined(group), ["Beat", "Pattern 1"]);
    assert_eq!(studio.app.undo_label(), Some("New pattern for Group 1"));
    assert_eq!(studio.app.side_by_side().len(), 2, "its first part is in the editor, with the other beside it");

    studio.run(Action::RenamePattern("Fill".into()));
    assert_eq!(studio.app.combined(group), ["Beat", "Fill"]);
    assert_eq!(studio.app.parts(group, "Fill").len(), 2, "both parts are renamed");
}

#[test]
fn beside_a_variation_stand_the_variations_of_its_number_or_else_the_originals() {
    let (mut studio, first, second, _) = with_a_beat();
    let (one, two) = (beat_of(&studio, first), beat_of(&studio, second));
    studio.run(Action::SelectPattern(one));
    studio.run(Action::AddVariationHere);
    let varied_one = studio.app.pattern().unwrap().id;
    assert_eq!(studio.app.side_by_side(), [varied_one, two], "the second module has no variation #2");

    studio.run(Action::SelectPattern(two));
    studio.run(Action::AddVariationHere);
    let varied_two = studio.app.pattern().unwrap().id;
    assert_eq!(studio.app.side_by_side(), [varied_one, varied_two]);
}

// ---- Modules that play one part

/// How loud the part of a sound is that is a steady tone of `hz`.
fn level_at(sound: &[f32], hz: f32) -> f32 {
    let turn = |i: usize| std::f32::consts::TAU * hz * i as f32 / RATE as f32;
    let (mut sin, mut cos) = (0.0, 0.0);
    for (i, x) in sound.iter().enumerate() {
        sin += x * turn(i).sin();
        cos += x * turn(i).cos();
    }
    2.0 * (sin * sin + cos * cos).sqrt() / sound.len() as f32
}

/// Two sines wired to the output, each turned down to an eighth of full level, so that the
/// two together are not too loud for the output.
fn two_quiet_sines() -> (Studio, Id, Id) {
    let (mut studio, first, second) = two_sines();
    for sine in [first, second] {
        studio.run(Action::SetModuleVolume { id: sine, volume: -12.0, done: true });
    }
    (studio, first, second)
}

/// Gives a module or a group a pattern with one note at its start, on this note key: 9 is the
/// A above middle C (440 Hz), and 21 the A above that (880 Hz).
fn a_pattern_of_one_note(studio: &mut Studio, part: Id, key: u32) -> Id {
    studio.run(Action::AddPattern(part));
    studio.run(Action::EnterNote(key));
    studio.app.pattern().unwrap().id
}

/// Makes a group of these modules, and gives its id.
fn group_of(studio: &mut Studio, modules: &[Id]) -> Id {
    studio.run(Action::Select(Selected::Module(modules[0])));
    modules[1..].iter().for_each(|module| studio.run(Action::SelectAlso(*module)));
    studio.run(Action::GroupSelected);
    let Selected::Group(group) = studio.app.view.selected else { panic!("{}", studio.app.status) };
    group
}

/// How loud the A at 440 Hz and the A at 880 Hz are in a beat of what plays. One quiet sine is
/// heard at an eighth of full level, and two in step at a quarter.
fn the_two_notes(studio: &mut Studio) -> (f32, f32) {
    studio.settle();
    studio.run(Action::Play);
    let sound = studio.sound(BEAT);
    studio.run(Action::Stop);
    studio.sound(BEAT);
    (level_at(&sound[BEAT / 2..], 440.0), level_at(&sound[BEAT / 2..], 880.0))
}

fn near(level: f32, wanted: f32) -> bool {
    (level - wanted).abs() < 0.006
}

fn plays(studio: &Studio, module: Id) -> Plays {
    studio.app.doc().module(module).unwrap().plays
}

#[test]
fn a_new_group_has_patterns_of_its_own_that_play_the_modules_in_it_as_one() {
    let (mut studio, first, second) = two_quiet_sines();
    let group = group_of(&mut studio, &[first, second]);
    assert_eq!(studio.app.status, "Group 1 holds 2 modules, and its patterns play 2 of them as one");
    assert_eq!((plays(&studio, first), plays(&studio, second)), (Plays::Part(group), Plays::Part(group)));

    studio.run(Action::AddGroupPattern(group));
    let pattern = studio.app.pattern().unwrap().clone();
    assert_eq!((pattern.module, studio.app.owner_name(&pattern)), (group, "Group 1".to_string()));
    assert_eq!(studio.app.doc().patterns.len(), 1, "one pattern, and not one for each module");
    studio.run(Action::EnterNote(9));
    let (low, high) = the_two_notes(&mut studio);
    assert!(near(low, 0.25) && near(high, 0.0), "both sines play the note: {low} and {high}");
}

#[test]
fn the_patterns_of_the_one_module_that_has_some_become_those_of_the_group() {
    let (mut studio, first, second) = two_quiet_sines();
    let pattern = a_pattern_of_one_note(&mut studio, second, 9);
    studio.run(Action::AddBlock { pattern, start: 0 });
    let group = group_of(&mut studio, &[first, second]);
    let doc = studio.app.doc();
    assert_eq!(doc.pattern(pattern).unwrap().module, group);
    assert_eq!((doc.looped(group), doc.looped(second)), (Some(pattern), None));
    assert_eq!(studio.app.group_blocks(group).len(), 1, "the block in the song went with it");
    let (low, _) = the_two_notes(&mut studio);
    assert!(near(low, 0.25), "both sines play it: {low}");

    // In the song the block plays both as well.
    studio.run(Action::SetSongMode(true));
    let (low, _) = the_two_notes(&mut studio);
    assert!(near(low, 0.25), "both sines play it in the song: {low}");

    // Making the group is one step to undo.
    studio.run(Action::Undo);
    let doc = studio.app.doc();
    assert_eq!((doc.groups.len(), doc.pattern(pattern).unwrap().module), (0, second));
    assert_eq!((doc.looped(second), plays(&studio, first)), (Some(pattern), Plays::Own));
}

#[test]
fn where_two_modules_have_patterns_each_goes_on_playing_its_own_until_it_is_told_not_to() {
    let (mut studio, first, second) = two_quiet_sines();
    let (low_a, high_a) =
        (a_pattern_of_one_note(&mut studio, first, 9), a_pattern_of_one_note(&mut studio, second, 21));
    let group = group_of(&mut studio, &[first, second]);
    assert_eq!(
        studio.app.status,
        "Group 1 holds 2 modules. More than one has patterns, so each still plays its own. \
         The panel of the group can put them together"
    );
    let (low, high) = the_two_notes(&mut studio);
    assert!(near(low, 0.125) && near(high, 0.125), "each sine plays its own note: {low} and {high}");
    studio.run(Action::SelectPattern(low_a));
    assert_eq!(studio.app.side_by_side(), [low_a, high_a]);

    // Told to play as one, the patterns of the first play both. Those of the other are kept.
    studio.run(Action::SelectPattern(high_a));
    studio.run(Action::AllPlayGroup(group));
    assert_eq!(studio.app.status, "The patterns of Group 1 play the modules in it as one");
    assert_eq!(studio.app.doc().pattern(low_a).unwrap().module, group);
    assert_eq!(studio.app.doc().pattern(high_a).unwrap().module, second);
    assert!(studio.app.led(second));
    assert_eq!(studio.app.pattern().unwrap().id, low_a, "a pattern that is not played is not in the editor");
    assert_eq!((studio.app.side_by_side(), studio.app.parts(group, "Pattern 1")), (vec![], vec![low_a]));
    // With the first muted it is the other that is heard.
    studio.run(Action::Toggle(first, Flag::Mute));
    let (low, high) = the_two_notes(&mut studio);
    assert!(near(low, 0.125) && near(high, 0.0), "the second plays the note of the first: {low} and {high}");
    studio.run(Action::Toggle(first, Flag::Mute));

    // Told to play its own part again, the other does.
    studio.run(Action::SetPlays { module: second, plays: Plays::Own });
    let (low, high) = the_two_notes(&mut studio);
    assert!(near(low, 0.125) && near(high, 0.125), "{low} and {high}");
}

#[test]
fn a_module_can_play_the_part_of_any_other_module() {
    let (mut studio, first, second) = two_quiet_sines();
    a_pattern_of_one_note(&mut studio, first, 9);
    studio.run(Action::SetPlays { module: second, plays: Plays::Part(first) });
    let name = |module: Id| studio.app.doc().module(module).unwrap().name.clone();
    assert_eq!(studio.app.status, format!("{} plays the part of {}", name(second), name(first)));
    let (low, _) = the_two_notes(&mut studio);
    assert!(near(low, 0.25), "both sines play the pattern of the first: {low}");
    // Its pattern is that of the first.
    let pattern = studio.app.doc().looped(first);
    studio.run(Action::OpenPattern(second));
    assert_eq!(studio.app.pattern().map(|pattern| pattern.id), pattern);

    // The first cannot play the part of the second at the same time.
    studio.run(Action::SetPlays { module: first, plays: Plays::Part(second) });
    assert_eq!(plays(&studio, first), Plays::Own, "{}", studio.app.status);

    // With the first gone, the second plays its own part again.
    studio.run(Action::Select(Selected::Module(first)));
    studio.run(Action::DeleteSelected);
    assert_eq!(plays(&studio, second), Plays::Own);
}

#[test]
fn a_module_brings_its_patterns_to_a_part_that_has_none() {
    let (mut studio, first, second) = two_quiet_sines();
    let pattern = a_pattern_of_one_note(&mut studio, second, 9);
    studio.run(Action::SetPlays { module: second, plays: Plays::Part(first) });
    assert_eq!(studio.app.doc().pattern(pattern).unwrap().module, first, "{}", studio.app.status);
    let (low, _) = the_two_notes(&mut studio);
    assert!(near(low, 0.25), "both play it: {low}");
}

#[test]
fn the_note_keys_play_every_module_that_plays_the_part_whichever_is_selected() {
    let (mut studio, first, second) = two_quiet_sines();
    let group = group_of(&mut studio, &[first, second]);
    for selected in [Selected::Group(group), Selected::Module(first), Selected::Module(second)] {
        studio.run(Action::Select(Selected::Nothing));
        studio.run(Action::Select(selected));
        assert_eq!(studio.app.keys_play_name().as_deref(), Some("Group 1"));
        studio.settle();
        studio.live.key(9, true);
        let sound = studio.sound(BEAT);
        studio.live.key(9, false);
        studio.sound(BEAT);
        let level = level_at(&sound[BEAT / 2..], 440.0);
        assert!(near(level, 0.25), "both sines play the key with {selected:?}: {level}");
    }
}

#[test]
fn in_a_new_group_the_synth_after_an_arpeggiator_plays_only_what_the_arpeggiator_sends() {
    let (mut studio, first, second) = two_quiet_sines();
    studio.run(Action::AddArpeggiatorFor { module: first });
    let Selected::Module(arpeggiator) = studio.app.view.selected else { panic!("{}", studio.app.status) };
    let group = group_of(&mut studio, &[first, second, arpeggiator]);
    assert_eq!(plays(&studio, arpeggiator), Plays::Part(group));
    assert_eq!(plays(&studio, second), Plays::Part(group));
    assert_eq!(plays(&studio, first), Plays::Nothing, "its note link brings it the notes of the arpeggiator");
    // It has no pattern to open, until it is given one of its own.
    studio.run(Action::OpenPattern(first));
    assert!(studio.app.status.ends_with("it plays what its note links bring"), "{}", studio.app.status);
    studio.run(Action::AddPattern(first));
    assert_eq!((plays(&studio, first), studio.app.pattern().unwrap().module), (Plays::Own, first));
}

#[test]
fn a_synth_that_had_the_patterns_keeps_playing_them_and_the_arpeggiator_before_it_plays_none() {
    let (mut studio, first, _) = two_quiet_sines();
    a_pattern_of_one_note(&mut studio, first, 9);
    studio.run(Action::AddArpeggiatorFor { module: first });
    let Selected::Module(arpeggiator) = studio.app.view.selected else { panic!("{}", studio.app.status) };
    let before = the_two_notes(&mut studio);
    let group = group_of(&mut studio, &[first, arpeggiator]);
    assert_eq!((plays(&studio, first), plays(&studio, arpeggiator)), (Plays::Part(group), Plays::Nothing));
    let after = the_two_notes(&mut studio);
    assert!(near(before.0, 0.125) && near(after.0, before.0), "it sounds as it did: {before:?} and {after:?}");
}

#[test]
fn a_module_put_into_a_group_plays_the_part_of_the_group_and_plays_its_own_when_it_is_taken_out() {
    let (mut studio, first, second) = two_quiet_sines();
    let pattern = a_pattern_of_one_note(&mut studio, first, 9);
    let group = group_of(&mut studio, &[first]);
    studio.run(Action::PutInGroup { id: second, group: Some(group) });
    assert_eq!(plays(&studio, second), Plays::Part(group), "{}", studio.app.status);
    studio.run(Action::PutInGroup { id: second, group: None });
    assert_eq!(plays(&studio, second), Plays::Own);

    // The last module that plays the part takes the patterns with it.
    studio.run(Action::PutInGroup { id: second, group: Some(group) });
    studio.run(Action::SetPlays { module: second, plays: Plays::Own });
    studio.run(Action::PutInGroup { id: first, group: None });
    assert_eq!(studio.app.doc().pattern(pattern).unwrap().module, first);
    assert_eq!((plays(&studio, first), studio.app.doc().looped(first)), (Plays::Own, Some(pattern)));
}

#[test]
fn a_group_that_is_taken_apart_leaves_its_patterns_with_the_first_module_and_sounds_the_same() {
    let (mut studio, first, second) = two_quiet_sines();
    let group = group_of(&mut studio, &[first, second]);
    let pattern = a_pattern_of_one_note(&mut studio, group, 9);
    studio.run(Action::AddBlock { pattern, start: 0 });
    let before = the_two_notes(&mut studio);
    studio.run(Action::Select(Selected::Group(group)));
    studio.run(Action::Ungroup);
    let name = &studio.app.doc().module(first).unwrap().name;
    assert_eq!(studio.app.status, format!("Group 1 is no longer a group: its patterns are those of {name}"));
    let doc = studio.app.doc();
    assert_eq!(doc.pattern(pattern).unwrap().module, first);
    assert_eq!((plays(&studio, first), plays(&studio, second)), (Plays::Own, Plays::Part(first)));
    let lanes: Vec<(Id, usize)> = doc.lanes.iter().map(|lane| (lane.module, lane.blocks.len())).collect();
    assert_eq!(lanes, [(first, 1)], "the lane of the group is gone, and its block is on that of the first");
    let after = the_two_notes(&mut studio);
    assert!(near(after.0, before.0), "{before:?} and {after:?}");
}

#[test]
fn deleting_a_group_deletes_its_patterns_and_its_lane() {
    let (mut studio, first, second) = two_quiet_sines();
    let group = group_of(&mut studio, &[first, second]);
    let pattern = a_pattern_of_one_note(&mut studio, group, 9);
    studio.run(Action::AddBlock { pattern, start: 0 });
    studio.run(Action::Select(Selected::Group(group)));
    studio.run(Action::DeleteSelected);
    let doc = studio.app.doc();
    assert_eq!((doc.groups.len(), doc.patterns.len(), doc.lanes.len()), (0, 0, 0));
    studio.run(Action::Undo);
    assert_eq!(studio.app.group_blocks(group).len(), 1);
}

#[test]
fn the_patterns_of_a_group_and_those_of_a_module_in_it_are_parts_of_one_combined_pattern() {
    let (mut studio, first, second) = two_quiet_sines();
    let third = studio.add_wired("noot.sine");
    let group = group_of(&mut studio, &[first, second, third]);
    studio.run(Action::SetPlays { module: third, plays: Plays::Own });
    studio.run(Action::AddGroupPattern(group));
    let of = |part: &Id| studio.app.doc().pattern(*part).unwrap().module;
    let parts = studio.app.side_by_side();
    assert_eq!(parts.iter().map(of).collect::<Vec<Id>>(), [group, third], "the group first, and then the module");

    // On the one lane of the group a block plays both, and they are handled as one.
    studio.run(Action::AddGroupBlock { group, start: 0 });
    let blocks = studio.app.group_blocks(group);
    assert_eq!((blocks.len(), studio.app.partners(blocks[0].id).len()), (1, 2));
    // Split out, the group has a lane for its own patterns, and the third sine has one.
    studio.run(Action::SplitGroup { id: group, split: true });
    assert_eq!(studio.app.partners(blocks[0].id), [blocks[0].id]);
}

#[test]
fn a_pattern_is_moved_to_another_part_with_its_variations_and_its_blocks() {
    let (mut studio, first, second) = two_quiet_sines();
    let pattern = a_pattern_of_one_note(&mut studio, first, 9);
    studio.run(Action::AddVariationHere);
    let variation = studio.app.pattern().unwrap().id;
    let beats = noot_core::TICKS_PER_BEAT;
    studio.run(Action::AddBlock { pattern, start: 0 });
    studio.run(Action::AddBlock { pattern: variation, start: 16 * beats });
    a_pattern_of_one_note(&mut studio, second, 21);

    studio.run(Action::MovePattern { pattern, to: second });
    let doc = studio.app.doc();
    let name = &doc.module(second).unwrap().name;
    assert_eq!(studio.app.status, format!("Pattern 1 2 is a pattern of {name} now, with its blocks in the song"));
    for id in [pattern, variation] {
        let moved = doc.pattern(id).unwrap();
        assert_eq!((moved.module, moved.name.as_str()), (second, "Pattern 1 2"), "the name was taken there");
    }
    let lane = doc.lanes.iter().find(|lane| lane.module == second).unwrap();
    assert_eq!(lane.blocks.iter().map(|block| block.pattern).collect::<Vec<Id>>(), [pattern, variation]);
    assert_eq!(doc.looped(first), None, "it has no pattern left to play");
    studio.run(Action::Undo);
    studio.run(Action::Undo);
    assert_eq!(studio.app.doc().pattern(pattern).unwrap().module, first);
}

#[test]
fn a_pattern_is_not_moved_where_one_of_its_blocks_would_lie_on_another() {
    let (mut studio, first, second) = two_quiet_sines();
    let pattern = a_pattern_of_one_note(&mut studio, first, 9);
    let other = a_pattern_of_one_note(&mut studio, second, 21);
    studio.run(Action::AddBlock { pattern, start: 0 });
    studio.run(Action::AddBlock { pattern: other, start: 0 });
    let before = studio.app.doc().clone();
    studio.run(Action::MovePattern { pattern, to: second });
    assert!(studio.app.status.contains("there is another block in the way"), "{}", studio.app.status);
    assert_eq!(*studio.app.doc(), before);
}

#[test]
fn a_pattern_is_copied_to_another_part_and_the_copy_is_shown() {
    let (mut studio, first, second) = two_quiet_sines();
    let pattern = a_pattern_of_one_note(&mut studio, first, 9);
    studio.run(Action::CopyPatternTo { pattern, to: second });
    let copy = studio.app.pattern().unwrap();
    assert_eq!((copy.module, copy.name.as_str()), (second, "Pattern 1"), "{}", studio.app.status);
    assert_eq!(copy.tracks, studio.app.doc().pattern(pattern).unwrap().tracks);
    assert_eq!(studio.app.doc().looped(second), Some(copy.id), "with no other, it is the one that plays");
    let (low, _) = the_two_notes(&mut studio);
    assert!(near(low, 0.25), "both sines play the note: {low}");
}

#[test]
fn an_envelope_in_a_group_is_started_by_the_notes_of_the_group() {
    let (mut studio, sine, _) = two_quiet_sines();
    let envelope = studio.add("noot.envelope");
    // It turns the sine up while a note is played.
    let level = 0;
    studio.run(Action::SetParam { module: sine, param: level, value: 0.2, done: true });
    studio.run(Action::AddControl { from: envelope, to: sine, param: level });
    let group = group_of(&mut studio, &[sine, envelope]);
    assert_eq!((plays(&studio, sine), plays(&studio, envelope)), (Plays::Part(group), Plays::Part(group)));
    a_pattern_of_one_note(&mut studio, group, 9);
    studio.settle();
    studio.run(Action::Play);
    studio.sound(BEAT / 2);
    let now = studio.app.moved(sine, level);
    assert!(now.is_some_and(|now| now > 0.4), "the note of the group started it: the level is at {now:?}");
}

#[test]
fn a_vocalnoot_in_a_group_sings_the_notes_of_the_group() {
    let mut studio = Studio::new();
    let (sine, singer) = (studio.add_wired("noot.sine"), studio.add_wired("noot.vocal"));
    studio.run(Action::SetWords { module: singer, slot: 0, text: "la".into(), done: true });
    let group = group_of(&mut studio, &[sine, singer]);
    a_pattern_of_one_note(&mut studio, group, 9);
    let pattern = studio.app.pattern().unwrap().clone();
    assert_eq!(studio.app.singer(group).map(|module| module.id), Some(singer));
    assert!(!studio.app.sung_in(&pattern, 0).is_empty(), "the Sung column has its words");
}

// ---- The group as a whole: its volume, its pan, and its mute, solo and bypass

#[test]
fn a_group_has_a_fader_a_pan_and_flags_that_are_undone_like_those_of_a_module() {
    let (mut studio, first, _) = two_quiet_sines();
    let second = studio.add_wired("noot.sine");
    let group = group_of(&mut studio, &[first, second]);
    let now = |studio: &Studio| {
        let group = studio.app.doc().group(group).unwrap();
        (group.volume, group.pan, group.mute, group.solo, group.bypass)
    };
    studio.run(Action::SetModuleVolume { id: group, volume: -6.0, done: true });
    studio.run(Action::SetModulePan { id: group, pan: 0.5, done: true });
    studio.keys(&["Alt+M"]);
    assert_eq!(now(&studio), (-6.0, 0.5, true, false, false));
    studio.keys(&["Alt+M", "Alt+S", "Alt+B"]);
    assert_eq!(now(&studio), (-6.0, 0.5, false, true, true));
    assert_eq!(studio.app.undo_label(), Some("Bypass Group 1"));
    studio.keys(&["Ctrl+Z"; 6]);
    assert_eq!(now(&studio), (0.0, 0.0, false, false, false));
}

#[test]
fn the_flags_in_the_pattern_editor_are_those_of_the_group_whose_pattern_is_shown() {
    let (mut studio, first, second) = two_quiet_sines();
    let group = group_of(&mut studio, &[first, second]);
    a_pattern_of_one_note(&mut studio, group, 9);
    studio.run(Action::ToggleSelected(Flag::Mute));
    assert!(studio.app.doc().group(group).unwrap().mute);
    let (low, _) = the_two_notes(&mut studio);
    assert!(near(low, 0.0), "{low}");
}

#[test]
fn a_group_has_a_strip_after_the_last_of_its_modules_which_the_keys_reach() {
    let (mut studio, first, second) = two_quiet_sines();
    let group = group_of(&mut studio, &[first, second]);
    let outer = {
        let delay = studio.add_wired("noot.delay");
        studio.run(Action::Select(Selected::Group(group)));
        studio.run(Action::SelectAlso(delay));
        studio.run(Action::GroupSelected);
        let Selected::Group(outer) = studio.app.view.selected else { panic!("{}", studio.app.status) };
        outer
    };
    let strips = studio.app.strips();
    let at = |id: Id| strips.iter().position(|strip| *strip == id).unwrap();
    assert_eq!(strips.len(), 6);
    assert_eq!(at(group), at(first).max(at(second)) + 1, "{strips:?}");
    assert!(at(outer) > at(group) && at(outer) < at(studio.main_out()));

    studio.run(Action::ShowMixer(true));
    studio.run(Action::Select(Selected::Module(strips[at(group) - 1])));
    studio.keys(&["Right", "Down"]);
    assert_eq!(studio.app.view.selected, Selected::Group(group));
    assert_eq!(studio.app.doc().group(group).unwrap().volume, -1.0);
}

#[test]
fn the_meter_of_a_group_shows_how_loud_it_is_where_its_sound_leaves_it() {
    let (mut studio, first, second) = two_quiet_sines();
    let group = group_of(&mut studio, &[first, second]);
    studio.run(Action::SetModulePan { id: group, pan: 1.0, done: true });
    a_pattern_of_one_note(&mut studio, group, 9);
    studio.settle();
    studio.run(Action::Play);
    studio.sound(BEAT);
    studio.app.tick();
    let (one, whole) = (studio.app.meter(first).sides, studio.app.meter(group).sides);
    // It is what the output of the group puts out. The two sines are alike, so they add up to
    // twice one of them.
    assert!(one[1] > 0.1 && (whole[1] - one[1] * 2.0).abs() < 0.005, "{one:?} {whole:?}");
    assert_eq!(whole[0], 0.0, "the pan of the group is in it");

    // The level of the group is in it too: 6 dB down is half as loud.
    studio.run(Action::SetModuleVolume { id: group, volume: -6.0, done: true });
    studio.sound(BEAT);
    studio.app.tick();
    let (one, lower) = (studio.app.meter(first).sides, studio.app.meter(group).sides);
    assert!((lower[1] - one[1] * 2.0 * 0.501).abs() < 0.005, "{one:?} {lower:?}");
    studio.run(Action::Toggle(group, Flag::Mute));
    studio.sound(BEAT);
    studio.app.tick();
    assert_eq!(studio.app.meter(group).sides, [0.0, 0.0], "and a group that is muted shows nothing");
}

// ---- Parts put together, and a track that one module plays

#[test]
fn two_parts_are_put_together_and_sound_the_same_until_a_track_is_given_to_another_module() {
    let (mut studio, first, second) = two_quiet_sines();
    a_pattern_of_one_note(&mut studio, first, 9);
    a_pattern_of_one_note(&mut studio, second, 21);
    let group = group_of(&mut studio, &[first, second]);
    let apart = the_two_notes(&mut studio);
    assert_eq!(studio.app.to_join(group), [first, second]);

    studio.run(Action::JoinParts(group));
    assert_eq!(studio.app.status, "The patterns in Group 1 are put together: each track is played by its module");
    assert!(studio.app.to_join(group).is_empty());
    let joined = studio.app.pattern().unwrap();
    assert_eq!((joined.module, joined.tracks.len(), studio.app.doc().patterns.len()), (group, 2, 1));
    let together = the_two_notes(&mut studio);
    assert!(near(apart.0, together.0) && near(apart.1, together.1), "{apart:?} {together:?}");

    // A sine plays one note at a time: the first now has both, and the second has none.
    studio.run(Action::SetTrackPlayer { track: 1, player: Some(first) });
    assert_eq!(studio.app.status, format!("Track 2 is played by {}", studio.app.name_of(first)));
    let (low, high) = the_two_notes(&mut studio);
    assert!(near(low + high, 0.125), "one note in all: {low} {high}");

    studio.keys(&["Ctrl+Z", "Ctrl+Z"]);
    assert_eq!(studio.app.doc().patterns.len(), 2, "one step puts both parts back");
    assert_eq!((plays(&studio, first), plays(&studio, second)), (Plays::Own, Plays::Own));
}

#[test]
fn parts_that_cannot_be_put_together_stay_as_they_are_and_the_status_says_why() {
    let (mut studio, first, second) = two_quiet_sines();
    let patterns = [first, second].map(|module| a_pattern_of_one_note(&mut studio, module, 9));
    studio.run(Action::SelectPattern(patterns[0]));
    studio.run(Action::SetSwing(Some(30)));
    let names = patterns.map(|id| studio.app.doc().pattern(id).unwrap().name.clone());
    let group = group_of(&mut studio, &[first, second]);
    studio.run(Action::JoinParts(group));
    let why = format!("{} and {} do not have the same swing", names[0], names[1]);
    assert_eq!(studio.app.status, format!("The patterns in Group 1 cannot be put together: {why}"));
    assert_eq!(studio.app.doc().patterns.len(), 2);
}

// ---- The output of a group

/// The sound links of the project, each as the names of the two modules it joins. The output
/// of a group is named after its group: "out of Group 1".
fn wires(studio: &Studio) -> Vec<String> {
    let doc = studio.app.doc();
    let name = |id: Id| match doc.group_with_out(id) {
        Some(group) => format!("out of {}", doc.group(group).unwrap().name),
        None => doc.module(id).unwrap().name.clone(),
    };
    let sound = doc.links.iter().filter(|link| link.kind == LinkKind::Audio);
    let mut wires: Vec<String> = sound.map(|link| format!("{} > {}", name(link.from), name(link.to))).collect();
    wires.sort();
    wires
}

#[test]
fn modules_that_are_put_into_a_group_sound_as_before_and_their_sound_leaves_by_its_output() {
    let (mut studio, first, second) = two_quiet_sines();
    a_pattern_of_one_note(&mut studio, first, 9);
    a_pattern_of_one_note(&mut studio, second, 21);
    assert_eq!(wires(&studio), ["Sine 2 > Main out", "Sine > Main out"]);
    let before = the_two_notes(&mut studio);
    assert!(near(before.0, 0.125) && near(before.1, 0.125), "{before:?}");

    let group = group_of(&mut studio, &[first, second]);
    assert_eq!(wires(&studio), ["Sine 2 > out of Group 1", "Sine > out of Group 1", "out of Group 1 > Main out"]);
    let after = the_two_notes(&mut studio);
    assert!(near(after.0, before.0) && near(after.1, before.1), "{after:?}");

    // Taken apart, they are linked as they were.
    studio.run(Action::Select(Selected::Group(group)));
    studio.run(Action::Ungroup);
    assert_eq!(wires(&studio), ["Sine 2 > Main out", "Sine > Main out"]);
    assert!(studio.app.doc().modules.iter().all(|module| module.kind != GROUP_OUT));
}

#[test]
fn a_link_from_a_module_in_a_group_to_the_outside_is_refused_and_the_status_line_says_what_to_do() {
    let (mut studio, first, _, group) = grouped();
    let delay = studio.add_wired("noot.delay");
    let links = studio.app.doc().links.len();
    studio.run(Action::AddLink { from: first, to: delay });
    assert_eq!(studio.app.status, "Sine is in Group 1: link it to the output of the group, and the output to Delay");
    assert_eq!(studio.app.doc().links.len(), links);

    // The output of the group is what goes to the outside.
    let out = studio.out_of(group);
    studio.run(Action::AddLink { from: out, to: delay });
    assert!(wires(&studio).contains(&"out of Group 1 > Delay".to_string()));
    // What comes into the group is free.
    let (filter, other) = (studio.add("noot.filter"), studio.add("noot.sine"));
    studio.run(Action::PutInGroup { id: filter, group: Some(group) });
    studio.run(Action::AddLink { from: other, to: filter });
    assert!(wires(&studio).contains(&"Sine 3 > Filter".to_string()), "{:?}", wires(&studio));
}

#[test]
fn modules_that_went_to_different_places_all_go_to_all_of_them_in_a_group_and_that_is_said() {
    let (mut studio, first, second) = two_sines();
    let delay = studio.add_wired("noot.delay");
    let to_the_card = studio.app.doc().links.iter().find(|link| link.from == second).unwrap().id;
    studio.run(Action::Select(Selected::Link(to_the_card)));
    studio.run(Action::DeleteSelected);
    studio.run(Action::AddLink { from: second, to: delay });
    group_of(&mut studio, &[first, second]);
    assert_eq!(
        studio.app.status,
        "Group 1 holds 2 modules. They went to different places: now all of them go to all of those, \
         through the output of the group"
    );
    assert!(wires(&studio).contains(&"out of Group 1 > Delay".to_string()));
    assert!(wires(&studio).contains(&"out of Group 1 > Main out".to_string()));
}

#[test]
fn the_output_of_a_group_is_not_deleted_by_itself_and_is_not_added_by_hand() {
    let (mut studio, _, _, group) = grouped();
    let out = studio.out_of(group);
    studio.run(Action::Select(Selected::Module(out)));
    studio.run(Action::DeleteSelected);
    assert_eq!(studio.app.status, "The output of a group goes when the group does: delete the group, or take it apart");
    assert!(studio.app.doc().module(out).is_some());

    let modules = studio.app.doc().modules.len();
    studio.run(Action::AddModule { kind: GROUP_OUT.into(), pos: [0.0, 0.0] });
    assert_eq!(studio.app.status, "A group gets its output when it is made: select modules and group them");
    assert_eq!(studio.app.doc().modules.len(), modules);
    assert!(studio.app.kinds_to_add().all(|kind| kind.descriptor.id.as_str() != GROUP_OUT));

    // Deleting the group deletes its output with it.
    studio.run(Action::Select(Selected::Group(group)));
    studio.run(Action::DeleteSelected);
    assert!(studio.app.doc().module(out).is_none() && studio.app.doc().groups.is_empty());
}

#[test]
fn the_output_of_a_group_has_no_strip_in_the_mixer() {
    let (studio, first, second, group) = grouped();
    let out = studio.out_of(group);
    let strips = studio.app.strips();
    assert!(!strips.contains(&out));
    assert!(strips.contains(&first) && strips.contains(&second) && strips.contains(&group));
}
