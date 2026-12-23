//! The effects loop: the one module that sound can leave and come back to.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_doc::{Id, LinkKind};
use noot_engine::MAX_CHUNK;
use noot_module_api::{ModuleTable, table};
use noot_modules::EffectsLoop;
use noot_modules::effects_loop::{DRY_WET, RETURN, SEND};

#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// Clicks on every beat go into an effects loop, and the loop goes to the sound card. What
/// the loop sends out goes through an effect and comes back to its return. The loop puts out
/// half dry sound and half of what comes back. Returns the rig, the loop, the effect, the
/// link that comes back, and the module that clicks.
fn clicks_through_a_loop(effect: &'static ModuleTable) -> (Rig, Id, Id, Id, Id) {
    let mut rig = Rig::new();
    let clicks = rig.add_alone(table::<Clicks>());
    let (around, effect) = (rig.add(table::<EffectsLoop>()), rig.add_alone(effect));
    rig.link(clicks, around);
    rig.edit(|e| e.add_link(LinkKind::Audio, (around, SEND), (effect, 0)).unwrap());
    let back = rig.edit(|e| e.add_link(LinkKind::Audio, (effect, 0), (around, RETURN)).unwrap());
    rig.set(around, DRY_WET, 0.5);
    rig.rows(clicks, 1, &[60]);
    (rig, around, effect, back, clicks)
}

#[test]
fn what_an_effects_loop_sends_out_comes_back_to_it_one_chunk_later_in_step_with_its_dry_sound() {
    let (mut rig, _, effect, ..) = clicks_through_a_loop(table::<Gain>());
    rig.set(effect, 0, 0.5);
    rig.play();
    assert_eq!(rig.controller.made_up(), MAX_CHUNK, "the output of the loop is one chunk late");
    let sound = rig.run(2 * BEAT);
    assert_eq!(clicks(&sound), [MAX_CHUNK, BEAT + MAX_CHUNK], "one click a beat, not two a little apart");
    assert_eq!(sound[MAX_CHUNK], 0.75, "half of the click, and half of the half that came back");
}

#[test]
fn the_dry_sound_of_an_effects_loop_waits_for_an_effect_that_is_late_itself() {
    let (mut rig, ..) = clicks_through_a_loop(table::<Late>());
    rig.play();
    assert_eq!(rig.controller.made_up(), MAX_CHUNK + LATE);
    let sound = rig.run(BEAT);
    assert_eq!((clicks(&sound), sound[MAX_CHUNK + LATE]), (vec![MAX_CHUNK + LATE], 1.0));
}

#[test]
fn another_way_to_the_sound_card_is_lined_up_with_the_output_of_an_effects_loop() {
    let (mut rig, _, effect, _, source) = clicks_through_a_loop(table::<Gain>());
    rig.set(effect, 0, 0.5);
    rig.link(source, rig.out);
    rig.play();
    let sound = rig.run(BEAT);
    assert_eq!((clicks(&sound), sound[MAX_CHUNK]), (vec![MAX_CHUNK], 1.75));
}

#[test]
fn what_an_effects_loop_sends_out_is_not_late_as_its_output_is() {
    // The effect is heard at the sound card too. That way is one chunk shorter than the way
    // through the return, and is held back by a chunk.
    let (mut rig, _, effect, ..) = clicks_through_a_loop(table::<Gain>());
    rig.link(effect, rig.out);
    rig.play();
    let sound = rig.run(BEAT);
    assert_eq!((clicks(&sound), sound[MAX_CHUNK]), (vec![MAX_CHUNK], 2.0), "dry 0.5, wet 0.5, and the effect 1");
}

#[test]
fn the_link_that_comes_back_has_a_volume_as_any_link_has() {
    let (mut rig, _, _, back, _) = clicks_through_a_loop(table::<Gain>());
    rig.edit(|e| e.set_link_volume(back, -60.0).unwrap());
    rig.play();
    assert_eq!(rig.run(BEAT)[MAX_CHUNK], 0.5, "the dry half alone");
}

#[test]
fn the_sound_card_can_ask_for_any_number_of_frames_and_the_loop_sounds_the_same() {
    let heard = |block: usize| {
        let (mut rig, _, effect, ..) = clicks_through_a_loop(table::<noot_modules::Delay>());
        rig.set(effect, noot_modules::delay::MIX, 1.0);
        rig.block = block;
        rig.play();
        rig.run(2 * BEAT)
    };
    let even = heard(256);
    assert!(peak(&even[BEAT / 2..BEAT]) > 0.01, "the echoes of the click came back");
    assert!(heard(37) == even, "chunks of 37 frames");
    assert!(heard(101) == even, "chunks of 64 and of 37 frames in turn");
}

#[test]
fn the_output_of_an_effects_loop_cannot_come_back_to_its_own_return() {
    let mut rig = Rig::new();
    let steady = rig.add_alone(table::<Steady>());
    let (around, gain) = (rig.add(table::<EffectsLoop>()), rig.add_alone(table::<Gain>()));
    rig.link(steady, around);
    rig.settle();
    assert_eq!(rig.run(1)[0], 1.0);

    rig.link(around, gain);
    rig.edit(|e| e.add_link(LinkKind::Audio, (gain, 0), (around, RETURN)).unwrap());
    let refused = rig.sync().unwrap_err();
    assert_eq!(
        refused,
        "the output of Effects loop comes back to its own return. Only what leaves by its send can come back"
    );
    assert_eq!(rig.run(1024)[1023], 1.0, "the old sound carries on");
}

#[test]
fn what_an_effects_loop_sends_out_cannot_come_back_to_one_of_its_other_inputs() {
    let mut rig = Rig::new();
    let (around, gain) = (rig.add(table::<EffectsLoop>()), rig.add_alone(table::<Gain>()));
    rig.edit(|e| e.add_link(LinkKind::Audio, (around, SEND), (gain, 0)).unwrap());
    rig.link(gain, around);
    let refused = rig.sync().unwrap_err();
    assert!(refused.starts_with("the links make a loop through"), "{refused}");
    assert!(refused.ends_with("Only an effects loop can have one, from its send to its return"), "{refused}");
}

#[test]
fn one_effects_loop_can_sit_inside_the_loop_of_another() {
    // The inner loop is the effect of the outer one. Each is one chunk late.
    let (mut rig, _, inner, ..) = clicks_through_a_loop(table::<EffectsLoop>());
    let gain = rig.add_alone(table::<Gain>());
    rig.edit(|e| e.add_link(LinkKind::Audio, (inner, SEND), (gain, 0)).unwrap());
    rig.edit(|e| e.add_link(LinkKind::Audio, (gain, 0), (inner, RETURN)).unwrap());
    rig.set(inner, DRY_WET, 1.0);
    rig.play();
    assert_eq!(rig.controller.made_up(), 2 * MAX_CHUNK);
    let sound = rig.run(BEAT);
    assert_eq!((clicks(&sound), sound[2 * MAX_CHUNK]), (vec![2 * MAX_CHUNK], 1.0));
}

#[test]
fn a_group_in_the_loop_that_is_bypassed_lets_the_sound_come_back_as_it_was_sent() {
    let (mut rig, _, effect, ..) = clicks_through_a_loop(table::<Gain>());
    rig.set(effect, 0, 0.5);
    let group = rig.edit(|e| e.add_group("Group", &[effect]).unwrap());
    rig.edit(|e| e.change_group(group, |g| g.bypass = true).unwrap());
    rig.play();
    let sound = rig.run(BEAT);
    assert_eq!(
        (clicks(&sound), sound[MAX_CHUNK]),
        (vec![MAX_CHUNK], 1.0),
        "half dry, and half the click that went past"
    );
}

#[test]
fn the_levels_of_the_run_order_have_no_gap_where_the_far_side_of_a_loop_is() {
    let (rig, ..) = clicks_through_a_loop(table::<Gain>());
    let levels: Vec<usize> = noot_engine::run_order(&rig.doc).unwrap().into_iter().map(|(_, level)| level).collect();
    assert_eq!(levels, [0, 1, 2, 3], "the clicks, the loop, the effect and the sound card");
}

#[test]
fn a_bypassed_group_does_not_take_what_comes_back_to_a_loop_for_what_the_loop_sends_out() {
    // The clicks go two ways into the group: into the loop, and by a late module to an effect
    // that feeds the return of the loop. Only the send of the loop leaves the group: straight
    // from the loop, or through one more module of the group.
    for send_leaves_through_a_module in [false, true] {
        let mut rig = Rig::new();
        let clicks_in = rig.add_alone(table::<Clicks>());
        let (around, late) = (rig.add_alone(table::<EffectsLoop>()), rig.add_alone(table::<Late>()));
        let (to_return, after_send) = (rig.add_alone(table::<Gain>()), rig.add(table::<Gain>()));
        rig.link(clicks_in, around);
        rig.link(clicks_in, late);
        rig.link(late, to_return);
        rig.edit(|e| e.add_link(LinkKind::Audio, (to_return, 0), (around, RETURN)).unwrap());
        rig.edit(|e| e.add_link(LinkKind::Audio, (around, SEND), (after_send, 0)).unwrap());
        rig.rows(clicks_in, 1, &[60]);
        let mut inside = vec![to_return, around];
        if send_leaves_through_a_module {
            inside.push(after_send);
        }
        let group = rig.edit(|e| e.add_group("Group", &inside).unwrap());
        rig.edit(|e| e.change_group(group, |g| g.bypass = true).unwrap());
        rig.play();
        let sound = rig.run(BEAT);
        assert_eq!((clicks(&sound), sound[0]), (vec![0], 1.0), "the click that went into the loop goes past, once");
    }
}
