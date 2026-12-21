use noot_doc::{Document, Edit, LinkKind};
use noot_engine::{OUT, offline};
use noot_module_api::{Module, ModuleTable, table};
use noot_tremolo::Tremolo;

const RATE: usize = 48_000;

/// Half a second of a sine note that goes through the tremolo, 4 times a second, at this depth:
/// the loudest sample of each hundredth of a second.
fn loudness(depth: f32) -> Vec<f32> {
    let mut kinds: Vec<&'static ModuleTable> = noot_modules::MODULES.to_vec();
    kinds.push(table::<Tremolo>());
    let mut edit = Edit::new(&Document::new("Tremolo"));
    let out = edit.add_module(OUT, "Main out", vec![0.0], 0, [0.0; 2]);
    let about = kinds.iter().find(|kind| kind.descriptor.id.as_str() == "noot.sine").unwrap().descriptor;
    let settings = about.params.as_slice().iter().map(|param| param.default).collect();
    let sine = edit.add_module("noot.sine", "Sine", settings, 0, [0.0; 2]);
    let tremolo = edit.add_module(Tremolo::DESCRIPTOR.id.as_str(), "Tremolo", vec![4.0, depth], 0, [0.0; 2]);
    edit.add_link(LinkKind::Audio, (sine, 0), (tremolo, 0)).unwrap();
    edit.add_link(LinkKind::Audio, (tremolo, 0), (out, 0)).unwrap();

    let (mut controller, mut engine, mut live, _) = noot_engine::start(RATE as f64, kinds);
    controller.update(&edit.finish("").0, &|_| None).unwrap();
    let note = noot_engine::LiveNote {
        module: sine,
        on: true,
        key: 0,
        step: 69,
        velocity: 1.0,
        at: None,
        slot: 0,
        effect: None,
    };
    live.notes.push(note).ok().unwrap();
    let sound = offline::render(&mut engine, RATE, 256);
    sound[RATE..].chunks(RATE / 50).map(|part| part.iter().fold(0.0, |top: f32, x| top.max(x.abs()))).collect()
}

#[test]
fn it_turns_the_sound_down_to_nothing_and_up_again_at_full_depth() {
    let loud = loudness(100.0);
    let (least, most) = loud.iter().fold((1.0f32, 0.0f32), |(least, most), x| (least.min(*x), most.max(*x)));
    assert!(least < 0.05 * most, "from {least} to {most}");
}

#[test]
fn it_leaves_the_sound_alone_at_no_depth() {
    let loud = loudness(0.0);
    assert!(loud.iter().all(|x| (x - loud[0]).abs() < 0.01 * loud[0]), "{loud:?}");
}
