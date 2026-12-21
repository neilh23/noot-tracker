//! Modules whose output is late, and how everything else is lined up with them.

mod common;

use common::*;
use noot_app::Action;

#[test]
fn nothing_is_made_up_until_a_late_module_is_on_the_way_to_the_output() {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    // The figure is for what is being played, so the engine is let run on after each change.
    studio.settle();
    assert_eq!(studio.app.latency_made_up(), None);

    // A limiter looks 5 ms ahead, so what comes out of it is 5 ms late.
    let limiter = studio.add("noot.limiter");
    studio.run(Action::AddLink { from: sine, to: limiter });
    studio.settle();
    assert_eq!(studio.app.latency_made_up(), None, "the limiter is not linked to the output yet");
    studio.run(Action::AddLink { from: limiter, to: studio.main_out() });
    studio.settle();
    assert_eq!(studio.app.latency_made_up(), Some(5.0));

    studio.keys(&["Ctrl+Z"]);
    studio.settle();
    assert_eq!(studio.app.latency_made_up(), None, "with the link to the output undone");
}

#[test]
fn a_sound_that_goes_both_straight_to_the_output_and_through_a_late_module_adds_up_cleanly() {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::Select(noot_app::Selected::Module(sine)));
    studio.settle();
    studio.live.key(9, true);
    studio.sound(RATE / 10);
    let one_way = peak(&studio.sound(RATE / 10));

    let limiter = studio.add("noot.limiter");
    studio.run(Action::AddLink { from: sine, to: limiter });
    studio.run(Action::AddLink { from: limiter, to: studio.main_out() });
    studio.run(Action::Select(noot_app::Selected::Module(sine)));
    studio.settle();
    studio.sound(RATE / 10);
    let two_ways = peak(&studio.sound(RATE / 10));
    // 5 ms apart, the two would be out of step with each other and add up to less.
    assert!((two_ways / one_way - 2.0).abs() < 0.01, "{one_way} one way, {two_ways} both ways");
}
