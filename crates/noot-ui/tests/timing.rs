//! What the module editor says about modules whose output is late.

mod common;

use common::Display;
use noot_app::Action;

#[test]
fn the_module_editor_says_how_much_latency_is_made_up_once_a_late_module_is_in_use() {
    let mut display = Display::new();
    let synth = display.add("noot.synth", [200.0, 200.0]);
    display.run(Action::AddLink { from: synth, to: display.main_out() });
    assert!(!display.shows("LATENCY MADE UP"), "nothing is late yet");

    // A limiter looks 5 ms ahead, so what comes out of it is 5 ms late.
    let limiter = display.add("noot.limiter", [400.0, 320.0]);
    display.run(Action::AddLink { from: synth, to: limiter });
    display.run(Action::AddLink { from: limiter, to: display.main_out() });
    // The figure is for what is being played. Here the engine only runs when it is asked
    // to, and takes one change at a time.
    (0..4).for_each(|_| display.play_on(1024));
    assert!(display.shows("Timing lined up automatically (5.0 ms)"));
    assert!(display.shows("LATENCY MADE UP") && display.shows("5.0 ms"), "on the output, where it is made up");
}
