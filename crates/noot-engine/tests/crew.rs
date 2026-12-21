//! Several cores: the modules that can run at the same time run on more than one thread, and
//! it sounds just the same.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_engine::{Crew, RecordFrom};
use noot_module_api::table;
use noot_modules::{Reverb, Synth};

/// Twelve synths that play all the time, each through a reverb of its own.
fn busy() -> Rig {
    let mut rig = Rig::new();
    for n in 0..12 {
        let (synth, reverb) = (rig.add_alone(table::<Synth>()), rig.add(table::<Reverb>()));
        rig.link(synth, reverb);
        rig.rows(synth, 4, &[48 + n, 55 + n, 60 + n, 64 + n]);
    }
    rig.sync().unwrap();
    rig
}

#[test]
fn a_crew_makes_the_same_sound_to_the_last_bit() {
    let sound = |threads: Option<usize>| {
        let mut rig = busy();
        if let Some(threads) = threads {
            rig.engine.set_crew(Crew::new(threads, || true));
        }
        rig.controller.play(0);
        rig.stereo(4 * BEAT)
    };
    let alone = sound(None);
    assert!(peak(&alone) > 0.1);
    for threads in [1, 3, 7] {
        assert!(sound(Some(threads)) == alone, "with {threads} more threads");
    }
}

#[test]
fn a_module_that_fails_on_another_thread_is_turned_off_and_the_rest_plays() {
    let mut rig = busy();
    rig.trap = false;
    rig.run(1024);
    let broken: Vec<_> = (0..4).map(|_| rig.add(table::<Panics>())).collect();
    assert!(rig.sync().unwrap());
    rig.engine.set_crew(Crew::new(3, || true));
    rig.controller.play(0);
    let sound = rig.run(BEAT);
    assert!(peak(&sound[BEAT / 2..]) > 0.1);
    assert!(broken.iter().all(|id| rig.controller.failed(*id)));
}

#[test]
fn a_module_can_be_recorded_while_a_crew_runs_it() {
    let recorded = |crew: bool| {
        let mut rig = busy();
        let synth = rig.doc.modules.iter().find(|module| module.kind == "noot.synth").unwrap().id;
        if crew {
            rig.engine.set_crew(Crew::new(3, || true));
        }
        rig.controller.record(Some(RecordFrom::Module(synth)));
        rig.controller.play(0);
        rig.run(BEAT);
        let mut sound = Vec::new();
        rig.controller.recorded(&mut sound, &mut Vec::new());
        sound
    };
    let alone = recorded(false);
    assert!(peak(&alone) > 0.01);
    assert!(recorded(true) == alone);
}
