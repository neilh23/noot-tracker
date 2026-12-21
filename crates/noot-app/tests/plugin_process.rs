//! A plugin that crashes, and the choice to run it in a process of its own. The choice holds
//! for the whole program, so it is tried apart from the other tests of plugins, and in one go.

mod common;

use common::Studio;
use noot_app::Action;
use noot_plugins::{bridge, scan};
use std::sync::Arc;

const GAIN: &str = "clap:test.gain";
/// Which setting of the gain plugin makes it crash.
const CRASH: usize = 2;

fn a_moment(studio: &mut Studio) {
    (0..4).for_each(|_| drop(studio.sound(1024)));
}

fn with_plugins(studio: &mut Studio) {
    let folder = studio.folder.join("plugins");
    if !folder.exists() {
        noot_test_plugin::copy_to(&folder);
    }
    let cache = studio.folder.join("plugins.json");
    let look = move |_: &[_], all| scan::look(std::slice::from_ref(&folder), &cache, all, &scan::describe);
    studio.app.set_plugins(Vec::new(), Arc::new(look));
    studio.app.wait();
}

#[test]
fn a_plugin_that_has_crashed_gets_a_process_of_its_own_from_then_on_and_the_user_can_choose() {
    // This program hosts nothing, and ends at once. That shows where the plugin was started.
    bridge::set_host("/bin/false".as_ref());
    let mut studio = Studio::new();
    with_plugins(&mut studio);
    studio.start_empty();
    let sine = studio.add_wired("clap:test.sine");
    let gain = studio.add_wired(GAIN);
    let set = |studio: &mut Studio, param: usize, value: f32| {
        studio.run(Action::SetParam { module: gain, param, value, done: true });
        a_moment(studio);
    };
    let how_it_is = |studio: &Studio| (studio.app.plugin_problem(gain), studio.app.plugin_is_apart(GAIN));
    set(&mut studio, 0, 1.5);
    assert_eq!(how_it_is(&studio), (None, false));

    set(&mut studio, CRASH, 1.0);
    assert_eq!(how_it_is(&studio), (Some("it has crashed".into()), true));
    assert_eq!(studio.app.status, "Test gain does not run: it has crashed");
    assert_eq!(studio.app.plugin_problem(sine), None);

    set(&mut studio, CRASH, 0.0);
    studio.run(Action::StartPlugin(gain));
    a_moment(&mut studio);
    assert_eq!(how_it_is(&studio), (Some("it crashed as it was made".into()), true), "it was started elsewhere");

    // The choice is kept for the next start of the program.
    let next = Studio::in_folder(studio.folder.clone());
    assert!(next.app.plugin_is_apart(GAIN));

    // Here again, it runs with what the project has for it.
    studio.run(Action::PluginApart(gain));
    a_moment(&mut studio);
    assert_eq!(how_it_is(&studio), (None, false));
    assert_eq!(studio.app.in_words(gain, 0, 1.5), "150 of 100");
}
