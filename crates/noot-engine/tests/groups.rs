//! What a group does to the sound that leaves it: its volume, its pan, mute, solo and bypass,
//! and how the pans of a module, of a link and of the groups stack.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_doc::{Dynamics, Group, Id};
use noot_engine::Crew;
use noot_module_api::table;

/// The levels of the left and the right once every fade is over.
fn level(rig: &mut Rig) -> [f32; 2] {
    assert!(rig.sync().unwrap());
    rig.run(4096);
    let sound = rig.stereo(1);
    [sound[0], sound[1]]
}

/// A level as a pan says where it is: -1 is hard left, 0 the middle and 1 hard right.
fn place([left, right]: [f32; 2]) -> f32 {
    (right - left) / left.max(right)
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.001)
}

/// A module that puts out 1.0 on both sides, in a group. Gives (rig, module, group).
fn in_a_group() -> (Rig, Id, Id) {
    let mut rig = Rig::new();
    let module = rig.add(table::<Steady>());
    let group = rig.edit(|e| e.add_group("Group", &[module]).unwrap());
    (rig, module, group)
}

fn change(rig: &mut Rig, group: Id, change: impl FnOnce(&mut Group)) {
    rig.edit(|e| e.change_group(group, change).unwrap());
}

#[test]
fn the_pan_of_a_group_is_added_to_that_of_the_module_and_stops_at_the_side() {
    for (module_at, group_at, heard) in
        [(0.0, 0.5, 0.5), (-1.0, 0.5, -0.5), (-0.5, 0.5, 0.0), (0.5, 0.5, 1.0), (1.0, 0.5, 1.0), (-1.0, 1.0, 0.0)]
    {
        let (mut rig, module, group) = in_a_group();
        rig.edit(|e| e.change_module(module, |m| m.pan = module_at).unwrap());
        change(&mut rig, group, |g| g.pan = group_at);
        let level = level(&mut rig);
        assert!((place(level) - heard).abs() < 0.001, "{module_at} and {group_at}: {level:?}");
        assert!((level[0].max(level[1]) - 1.0).abs() < 0.001, "the louder side is as loud as ever");
    }
}

#[test]
fn the_pans_of_groups_in_groups_are_all_added_before_the_sum_is_held_at_the_side() {
    for (module_at, inner_at, outer_at, heard) in [(-1.0, 0.5, 0.5, 0.0), (-0.5, -1.0, 1.0, -0.5)] {
        let (mut rig, module, inner) = in_a_group();
        let outer = rig.edit(|e| e.add_group("Outer", &[inner]).unwrap());
        rig.edit(|e| e.change_module(module, |m| m.pan = module_at).unwrap());
        change(&mut rig, inner, |g| g.pan = inner_at);
        change(&mut rig, outer, |g| g.pan = outer_at);
        let level = level(&mut rig);
        assert!((place(level) - heard).abs() < 0.001, "{module_at}, {inner_at}, {outer_at}: {level:?}");
    }
}

#[test]
fn the_pan_of_a_link_is_added_to_that_of_the_module() {
    let mut rig = Rig::new();
    let module = rig.add_alone(table::<Steady>());
    let link = rig.link(module, rig.out);
    rig.edit(|e| e.change_module(module, |m| m.pan = -1.0).unwrap());
    rig.edit(|e| e.change_link(link, |l| l.pan = 1.0).unwrap());
    assert_eq!(level(&mut rig), [1.0, 1.0], "hard left and hard right are the middle, and not silence");
}

/// A module that is hard left, through an effect that changes nothing, both in a group.
fn through_an_effect() -> (Rig, Id) {
    let mut rig = Rig::new();
    let module = rig.add_alone(table::<Steady>());
    let effect = rig.add(table::<Gain>());
    rig.link(module, effect);
    rig.edit(|e| e.change_module(module, |m| m.pan = -1.0).unwrap());
    let group = rig.edit(|e| e.add_group("Group", &[module, effect]).unwrap());
    (rig, group)
}

#[test]
fn what_leaves_by_an_effect_is_moved_over_by_the_pan_of_the_group_and_nothing_is_lost() {
    let (mut rig, group) = through_an_effect();
    let whole = level(&mut rig)[0];
    assert!(whole > 0.0 && level(&mut rig)[1] == 0.0, "it is hard left");

    change(&mut rig, group, |g| g.pan = 0.5);
    let [left, right] = level(&mut rig);
    assert!((left - right).abs() < 0.001 && left > 0.3 * whole, "half of it is moved over: {left} {right}");

    change(&mut rig, group, |g| g.pan = 1.0);
    let [left, right] = level(&mut rig);
    assert!(left == 0.0 && (right - whole / 2f32.sqrt()).abs() < 0.001, "all of it is moved over: {left} {right}");
}

#[test]
fn the_volume_and_the_mute_of_a_group_work_once_on_whatever_leaves_it() {
    let (mut rig, group) = through_an_effect();
    let whole = level(&mut rig)[0];
    change(&mut rig, group, |g| g.volume = -6.0206);
    assert!((level(&mut rig)[0] - whole / 2.0).abs() < 0.001, "only the link out of the group is turned down");
    change(&mut rig, group, |g| g.volume = noot_doc::SILENT);
    assert_eq!(level(&mut rig), [0.0; 2], "at the bottom nothing is heard");
    change(&mut rig, group, |g| (g.volume, g.mute) = (0.0, true));
    assert_eq!(level(&mut rig), [0.0; 2]);
}

#[test]
fn a_group_that_holds_the_output_works_on_the_way_to_the_sound_card() {
    let mut rig = Rig::new();
    rig.add(table::<Steady>());
    let out = rig.out;
    let group = rig.edit(|e| e.add_group("Group", &[out]).unwrap());
    change(&mut rig, group, |g| g.volume = -6.0206);
    assert!(near(level(&mut rig), [0.5, 0.5]));
}

#[test]
fn the_solo_of_a_group_leaves_on_everything_in_it_and_where_its_sound_goes() {
    let (mut rig, module, group) = in_a_group();
    rig.set(module, 0, 0.25);
    let other = rig.add(table::<Steady>());
    rig.set(other, 0, 0.5);
    assert!(near(level(&mut rig), [0.75, 0.75]));
    change(&mut rig, group, |g| g.solo = true);
    assert!(near(level(&mut rig), [0.25, 0.25]));
}

/// A source through an effect that halves it twice, the two halves in a group.
fn effects_in_a_group() -> (Rig, Id, Id) {
    let mut rig = Rig::new();
    let source = rig.add_alone(table::<Steady>());
    let (first, second) = (rig.add_alone(table::<Gain>()), rig.add(table::<Gain>()));
    rig.link(source, first);
    rig.link(first, second);
    rig.set(first, 0, 0.5);
    rig.set(second, 0, 0.5);
    let group = rig.edit(|e| e.add_group("Group", &[first, second]).unwrap());
    (rig, source, group)
}

#[test]
fn a_group_that_is_bypassed_lets_what_comes_in_through_as_it_is() {
    let (mut rig, _, group) = effects_in_a_group();
    assert!(near(level(&mut rig), [0.25, 0.25]));
    change(&mut rig, group, |g| g.bypass = true);
    assert!(near(level(&mut rig), [1.0, 1.0]));
    change(&mut rig, group, |g| g.volume = -6.0206);
    assert!(near(level(&mut rig), [0.5, 0.5]), "the volume of the group still works, as on a module");
    change(&mut rig, group, |g| g.bypass = false);
    assert!(near(level(&mut rig), [0.125, 0.125]));
}

#[test]
fn a_sound_that_goes_two_ways_through_a_bypassed_group_goes_past_it_once() {
    let mut rig = Rig::new();
    let source = rig.add_alone(table::<Steady>());
    let (one, other) = (rig.add(table::<Gain>()), rig.add(table::<Gain>()));
    rig.link(source, one);
    rig.link(source, other);
    let group = rig.edit(|e| e.add_group("Group", &[one, other]).unwrap());
    // Each of the two links into the group goes on past it, as each is a way in.
    change(&mut rig, group, |g| g.bypass = true);
    let both = level(&mut rig)[0];
    assert!((both - 2.0).abs() < 0.001, "{both}");

    // One way in that is split inside goes past it once.
    let mut rig = Rig::new();
    let source = rig.add_alone(table::<Steady>());
    let into = rig.add_alone(table::<Gain>());
    let (one, other) = (rig.add(table::<Gain>()), rig.add(table::<Gain>()));
    rig.link(source, into);
    rig.link(into, one);
    rig.link(into, other);
    let group = rig.edit(|e| e.add_group("Group", &[into, one, other]).unwrap());
    change(&mut rig, group, |g| g.bypass = true);
    assert!((level(&mut rig)[0] - 1.0).abs() < 0.001);
}

#[test]
fn a_group_of_sources_has_nothing_to_bypass() {
    let (mut rig, _, group) = in_a_group();
    change(&mut rig, group, |g| g.bypass = true);
    assert_eq!(level(&mut rig), [1.0, 1.0]);
}

#[test]
fn a_bypassed_group_keeps_the_sound_in_time_with_the_other_ways() {
    let mut rig = Rig::new();
    let source = rig.add(table::<Clicks>());
    let late = rig.add(table::<Late>());
    rig.link(source, late);
    rig.rows(source, 1, &[60]);
    let group = rig.edit(|e| e.add_group("Group", &[late]).unwrap());
    change(&mut rig, group, |g| g.bypass = true);
    rig.play();
    let sound = rig.run(1000);
    let clicks: Vec<(usize, f32)> = sound.iter().copied().enumerate().filter(|(_, x)| *x > 0.1).collect();
    assert_eq!(clicks, [(LATE, 2.0)], "the sound past the group and the sound beside it come together");
}

#[test]
fn turning_the_bypass_or_the_pan_of_a_group_does_not_click() {
    let (mut rig, _, group) = effects_in_a_group();
    level(&mut rig);
    for n in 0..4 {
        change(&mut rig, group, |g| (g.bypass, g.pan) = (n % 2 == 0, if n < 2 { 1.0 } else { -1.0 }));
        assert!(rig.sync().unwrap());
        let sound = rig.stereo(4096);
        for side in 0..2 {
            let step = sound.chunks(2).map(|f| f[side]).collect::<Vec<_>>();
            let step = step.windows(2).map(|two| (two[1] - two[0]).abs()).fold(0.0, f32::max);
            assert!(step < 0.02, "a step of {step}");
        }
    }
}

#[test]
fn the_makeup_gain_of_the_compressor_on_a_link_comes_after_it_and_before_the_volume() {
    let mut rig = Rig::new();
    let module = rig.add_alone(table::<Steady>());
    let link = rig.link(module, rig.out);
    let compressor = |makeup| Some(Dynamics::Compressor { threshold: -20.0, ratio: 4.0, makeup });
    let db = |rig: &mut Rig| {
        assert!(rig.sync().unwrap());
        rig.run(24_000);
        20.0 * rig.run(1)[0].log10()
    };
    rig.edit(|e| e.change_link(link, |l| l.dynamics = compressor(0.0)).unwrap());
    assert!((db(&mut rig) - -15.0).abs() < 0.05);
    rig.edit(|e| e.change_link(link, |l| l.dynamics = compressor(12.0)).unwrap());
    assert!((db(&mut rig) - -3.0).abs() < 0.05, "the same compression, and then 12 dB more");
    rig.edit(|e| e.change_link(link, |l| l.volume = -6.0).unwrap());
    assert!((db(&mut rig) - -9.0).abs() < 0.05);
    // A sound that is too quiet for the compressor is turned up all the same.
    rig.set(module, 0, 0.01);
    assert!((db(&mut rig) - -34.0).abs() < 0.1);
}

/// Two modules that play one part, whose two tracks each play a note on the first row. What
/// each is played is heard as the step of the note. Gives (rig, first, second, pattern).
fn one_part_for_two() -> (Rig, Id, Id, Id) {
    let mut rig = Rig::new();
    let (first, second) = (rig.add(table::<Heard>()), rig.add(table::<Heard>()));
    rig.edit(|e| e.set_plays(second, noot_doc::Plays::Part(first)).unwrap());
    let pattern = rig.pattern(first, 4, 4, &[(0, 0, note(1)), (1, 1, note(10))]);
    (rig, first, second, pattern)
}

fn only(rig: &mut Rig, pattern: Id, track: usize, player: Id) {
    let alone = |track: &mut std::sync::Arc<noot_doc::Track>| std::sync::Arc::make_mut(track).player = Some(player);
    rig.edit(|e| e.change_pattern(pattern, |p| alone(&mut p.tracks[track])).unwrap());
}

#[test]
fn a_track_is_played_by_every_module_of_the_part_or_by_one_alone() {
    let row = BEAT / 4;
    let heard = |rig: &mut Rig| {
        rig.play();
        let sound = rig.run(2 * row);
        [sound[0], sound[row]]
    };
    let (mut rig, ..) = one_part_for_two();
    assert_eq!(heard(&mut rig), [2.0, 20.0], "both play both");

    let (mut rig, first, second, pattern) = one_part_for_two();
    only(&mut rig, pattern, 0, first);
    only(&mut rig, pattern, 1, second);
    assert_eq!(heard(&mut rig), [1.0, 10.0], "each plays its own track");

    let (mut rig, _, second, pattern) = one_part_for_two();
    rig.edit(|e| e.change_link(e.doc().links[0].id, |l| l.muted = true).unwrap());
    only(&mut rig, pattern, 1, second);
    assert_eq!(heard(&mut rig), [1.0, 10.0], "the second plays the track for all, and the one that is its own");
}

#[test]
fn a_note_of_a_track_that_one_module_plays_is_let_go_when_the_song_goes_on() {
    let mut rig = Rig::new();
    let (first, second) = (rig.add_alone(table::<noot_modules::Synth>()), rig.add(table::<noot_modules::Synth>()));
    rig.edit(|e| e.set_plays(second, noot_doc::Plays::Part(first)).unwrap());
    let pattern = rig.pattern(first, 16, 4, &[(0, 0, note(60))]);
    only(&mut rig, pattern, 0, second);
    rig.block(pattern, 0, 2);
    rig.play_song();
    rig.engine.set_crew(Crew::new(1, || true));
    assert!(peak(&rig.run(2 * BEAT)) > 0.05);
    rig.run(4 * BEAT);
    assert!(peak(&rig.run(BEAT)) < 0.001, "the note ends with the block");
}
