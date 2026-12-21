//! What comes in from the sound card: heard through a module, and recorded.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use assert_no_alloc::assert_no_alloc;
use common::{BEAT, Clicks, RATE, Rig, Steady};
use noot_core::TICKS_PER_BEAT;
use noot_doc::Id;
use noot_engine::{Held, LiveNote, Mark, RecordFrom, Turn};
use noot_module_api::{Descriptor, Module, NOTE_ON, Port, Process, table};
use noot_modules::SoundIn;

/// Plays the engine with this coming in, left and right in turn, and gives what goes out.
fn with(rig: &mut Rig, sound_in: &[f32]) -> Vec<f32> {
    let mut out = vec![0.0; sound_in.len()];
    for (sound_in, out) in sound_in.chunks(rig.block * 2).zip(out.chunks_mut(rig.block * 2)) {
        assert_no_alloc(|| rig.engine.process_with(sound_in, out));
    }
    out
}

/// A sound that says where it is: frame 5 is 0.0005 on the left and -0.0005 on the right.
fn counted(frames: usize) -> Vec<f32> {
    (0..frames).flat_map(|i| [i as f32 * 1e-4, i as f32 * -1e-4]).collect()
}

/// All that has been recorded, and what the song did meanwhile.
fn recorded(rig: &mut Rig) -> (Vec<f32>, Vec<Mark>) {
    let (mut sound, mut marks) = (Vec::new(), Vec::new());
    rig.controller.recorded(&mut sound, &mut marks);
    (sound, marks)
}

fn plays(frame: usize, beat: i64) -> Mark {
    Mark { frame: frame as u64, turn: Turn::Plays(beat * TICKS_PER_BEAT) }
}

fn with_an_input() -> (Rig, Id) {
    let mut rig = Rig::new();
    let input = rig.add(table::<SoundIn>());
    assert!(rig.sync().unwrap());
    rig.run(1024);
    (rig, input)
}

#[test]
fn what_comes_in_from_the_sound_card_is_heard_through_its_module() {
    let (mut rig, _) = with_an_input();
    let sound = counted(1000);
    let out = with(&mut rig, &sound);
    assert!(sound.iter().zip(&out).all(|(a, b)| (a - b).abs() < 1e-6), "in the same block, with nothing in between");
    assert!(rig.stereo(64).iter().all(|x| *x == 0.0), "where nothing comes in, it is silent");
}

#[test]
fn a_muted_input_is_not_heard_and_is_recorded_all_the_same() {
    let (mut rig, input) = with_an_input();
    rig.edit(|e| e.change_module(input, |m| m.mute = true).unwrap());
    assert!(rig.sync().unwrap());
    rig.run(1024);

    rig.controller.record(Some(RecordFrom::Module(input)));
    let sound = counted(1000);
    assert!(with(&mut rig, &sound).iter().all(|x| *x == 0.0));
    rig.controller.record(None);
    rig.run(64);

    let (kept, marks) = recorded(&mut rig);
    assert!(kept.len() == 2000 && kept.iter().zip(&sound).all(|(a, b)| (a - b).abs() < 1e-6));
    assert_eq!(marks, [Mark { frame: 1000, turn: Turn::Ended }], "nothing played, so it says nothing of the song");
}

#[test]
fn a_recording_says_where_the_song_was_and_where_it_jumped_to() {
    let (mut rig, _) = with_an_input();
    let clicks = rig.add(table::<Clicks>());
    let pattern = rig.rows(clicks, 1, &[60]);
    rig.block(pattern, 0, 4);
    rig.edit(|e| e.set_loop(Some((0, 2 * TICKS_PER_BEAT))).unwrap());
    assert!(rig.sync().unwrap());
    rig.run(1024);
    rig.controller.record(Some(RecordFrom::SoundCard));
    rig.controller.play_song(TICKS_PER_BEAT);
    with(&mut rig, &vec![0.0; 2 * 2 * BEAT]);
    rig.controller.stop();
    rig.controller.record(None);
    rig.run(64);

    let (sound, marks) = recorded(&mut rig);
    assert_eq!(sound.len(), 2 * 2 * BEAT);
    let last = Mark { frame: 2 * BEAT as u64, turn: Turn::Ended };
    assert_eq!(marks, [plays(0, 1), plays(BEAT, 0), last], "it went round after a beat");
}

#[test]
fn what_any_module_puts_out_can_be_recorded() {
    let mut rig = Rig::new();
    let clicks = rig.add(table::<Clicks>());
    rig.rows(clicks, 1, &[60, 60]);
    rig.play();
    rig.controller.record(Some(RecordFrom::Module(clicks)));
    let heard = rig.stereo(2 * BEAT);
    assert_eq!(recorded(&mut rig).0, heard);
    assert_eq!(heard.iter().filter(|x| **x > 0.0).count(), 4, "two clicks, on both sides");
}

#[test]
fn a_recording_that_nobody_takes_away_ends_and_says_so() {
    let mut rig = Rig::new();
    let steady = rig.add(table::<Steady>());
    assert!(rig.sync().unwrap());
    rig.controller.record(Some(RecordFrom::Module(steady)));
    rig.run(11 * RATE as usize);
    let (sound, marks) = recorded(&mut rig);
    assert!(sound.len() <= 2 * 10 * RATE as usize && sound.len() > 2 * 9 * RATE as usize);
    assert_eq!(marks, [Mark { frame: sound.len() as u64 / 2, turn: Turn::Ended }]);
}

/// Puts out how late it was told that the sound at its input is. It stands in for the looper,
/// which takes the delay off by itself: what it puts out is not late.
struct HowLate;

impl Module for HowLate {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.looper", "Looper").inputs(&[Port::stereo("in")]).outputs(&[Port::stereo("out")]);

    fn new() -> Self {
        HowLate
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let late = p.late as f32;
        p.outputs.port(0).fill(late);
    }
}

#[test]
fn a_module_is_told_how_late_the_sound_card_is_and_that_any_other_sound_is_not() {
    let mut modules = noot_modules::MODULES.to_vec();
    modules.retain(|module| module.descriptor.id.as_str() != HowLate::DESCRIPTOR.id.as_str());
    modules.extend([table::<HowLate>(), table::<Steady>()]);
    let mut rig = Rig::new();
    (rig.controller, rig.engine, _, rig.midi) = noot_engine::start(RATE, modules);
    let looper = rig.add(table::<HowLate>());
    let input = rig.add_alone(table::<SoundIn>());
    let through = rig.add_alone(table::<noot_modules::Filter>());
    rig.link(input, through);
    let link = rig.link(through, looper);
    rig.controller.set_late(900);
    assert!(rig.sync().unwrap());
    assert_eq!(rig.run(1024)[1000], 900.0, "an effect in between changes nothing");
    let late = |rig: &Rig, id| rig.controller.late(RecordFrom::Module(id));
    assert_eq!([late(&rig, input), late(&rig, through), late(&rig, looper)], [900, 900, 0]);
    assert_eq!(rig.controller.late(RecordFrom::SoundCard), 900);

    let steady = rig.add_alone(table::<Steady>());
    rig.edit(|e| e.remove_link(link).unwrap());
    rig.link(steady, looper);
    assert!(rig.sync().unwrap());
    assert_eq!(rig.run(1024)[1000], 0.0);
}

/// Holds two sounds: 40 000 frames that count up, and one frame. A note makes the first sound
/// 39 000 frames long, as a loop that is recorded again changes.
struct Keeps([Vec<f32>; 2]);

impl Module for Keeps {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.keeps", "Keeps").outputs(&[Port::stereo("out")]);

    fn new() -> Self {
        Keeps([(0..40_000).map(|i| i as f32).collect(), vec![7.0]])
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        p.outputs.port(0).fill(0.0);
        if p.events.iter().any(|e| e.kind == NOTE_ON) {
            self.0[0].truncate(39_000);
        }
        if let Some(asked) = &mut p.asked
            && let Some(sound) = self.0.get(asked.slot())
        {
            asked.answer(sound, sound);
        }
    }
}

#[test]
fn a_module_hands_over_the_sounds_it_holds_when_it_is_asked() {
    let modules = [noot_modules::MODULES, &[table::<Keeps>()]].concat();
    let mut rig = Rig::new();
    (rig.controller, rig.engine, _, rig.midi) = noot_engine::start(RATE, modules);
    let keeps = rig.add(table::<Keeps>());
    assert!(rig.sync().unwrap());
    rig.run(256);
    (0..3).for_each(|slot| rig.controller.ask(keeps, slot));
    rig.controller.ask(99, 0);

    let mut answers = Vec::new();
    for _ in 0..20 {
        rig.run(256);
        answers.extend(rig.controller.held());
    }
    let sound: Vec<f32> = (0..40_000).flat_map(|i| [i as f32; 2]).collect();
    let held = |module, slot, sound| Held { module, slot, sound, whole: true };
    let nothing = Vec::new;
    let expected =
        [held(keeps, 0, sound), held(keeps, 1, vec![7.0; 2]), held(keeps, 2, nothing()), held(99, 0, nothing())];
    assert!(answers == expected, "in the order they were asked for, and nothing where there is nothing");
}

/// A rig with two of `Keeps`, which is given a chunk at a time: a long sound takes ten.
fn two_that_keep() -> (Rig, Id, Id) {
    let modules = [noot_modules::MODULES, &[table::<Keeps>()]].concat();
    let mut rig = Rig::new();
    let live;
    (rig.controller, rig.engine, live, rig.midi) = noot_engine::start(RATE, modules);
    rig.notes = live.notes;
    let (keeps, other) = (rig.add(table::<Keeps>()), rig.add(table::<Keeps>()));
    assert!(rig.sync().unwrap());
    rig.block = 64;
    rig.run(256);
    (rig, keeps, other)
}

/// What the modules answered in the next 40 chunks: the module, the slot, how many frames,
/// and whether that is the whole sound.
fn answered(rig: &mut Rig) -> Vec<(Id, usize, usize, bool)> {
    let mut answers = Vec::new();
    for _ in 0..40 {
        rig.run(64);
        answers.extend(rig.controller.held());
    }
    answers.iter().map(|held| (held.module, held.slot, held.sound.len() / 2, held.whole)).collect()
}

#[test]
fn a_sound_that_changes_while_it_is_handed_over_is_not_whole_and_the_next_question_is_answered() {
    let (mut rig, keeps, other) = two_that_keep();
    rig.controller.ask(keeps, 0);
    rig.controller.ask(other, 0);
    rig.run(64);
    // A note makes the long sound of the first another length, as a loop that is recorded again is.
    let note = LiveNote { module: keeps, on: true, key: 1, step: 60, velocity: 1.0, slot: 0, at: None, effect: None };
    rig.notes.push(note).unwrap();
    assert_eq!(answered(&mut rig), [(keeps, 0, 40_000, false), (other, 0, 40_000, true)]);
}

#[test]
fn a_module_that_goes_while_its_sound_is_handed_over_does_not_hold_up_the_next_question() {
    let (mut rig, keeps, other) = two_that_keep();
    rig.controller.ask(keeps, 0);
    rig.controller.ask(other, 1);
    rig.run(64);
    rig.edit(|e| e.remove_module(keeps).unwrap());
    assert!(rig.sync().unwrap());
    assert_eq!(answered(&mut rig), [(keeps, 0, 40_000, false), (other, 1, 1, true)]);
}

#[test]
fn the_click_that_measures_the_delay_starts_with_the_recording() {
    let mut rig = Rig::new();
    assert!(rig.sync().unwrap());
    rig.run(256);
    rig.controller.record(Some(RecordFrom::SoundCard));
    rig.controller.click();
    // The sound card is a cable from its output to its input, 300 frames long.
    let mut heard = vec![0.0; 300 * 2];
    for _ in 0..8 {
        let mut out = vec![0.0; 256 * 2];
        let from = heard.len() - 300 * 2;
        let back = heard[from..from + 256 * 2].to_vec();
        rig.engine.process_with(&back, &mut out);
        heard.extend(out);
    }
    let (sound, _) = recorded(&mut rig);
    assert_eq!(sound.iter().position(|x| *x > 0.25), Some(300 * 2));
    assert_eq!(sound.iter().filter(|x| **x > 0.0).count(), 2 * 96, "and it is two thousandths of a second long");
}
