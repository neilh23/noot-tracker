//! A real engine with plugins in it.
#![allow(dead_code)]

use noot_core::Sample;
use noot_doc::{Cell, Document, Edit, Id, LinkKind, Note};
use noot_engine::{Controller, Engine};
use noot_module_api::ModuleTable;
use noot_plugins::Live;
use std::collections::HashMap;
use std::sync::Arc;

pub const RATE: f64 = 48_000.0;

pub struct Rig {
    pub controller: Controller,
    pub engine: Engine,
    pub doc: Document,
    pub samples: HashMap<String, Arc<Sample>>,
}

impl Rig {
    pub fn new(plugins: &[&'static ModuleTable]) -> Self {
        let kinds = noot_modules::MODULES.iter().chain(plugins).copied().collect();
        let (controller, engine, ..) = noot_engine::start(RATE, kinds);
        Self { controller, engine, doc: Document::new("Plugins"), samples: HashMap::new() }
    }

    pub fn edit<T>(&mut self, change: impl FnOnce(&mut Edit) -> T) -> T {
        let mut edit = Edit::new(&self.doc);
        let made = change(&mut edit);
        self.doc = edit.finish("").0;
        self.update();
        made
    }

    pub fn update(&mut self) {
        let samples = &self.samples;
        // The engine takes up one change of the project at a time.
        while !self.controller.update(&self.doc, &|hash| samples.get(hash).cloned()).unwrap() {
            noot_engine::offline::render(&mut self.engine, 64, 64);
        }
    }

    /// Plays, and gives the left side.
    pub fn hear(&mut self, frames: usize) -> Vec<f32> {
        let sound = noot_engine::offline::render(&mut self.engine, frames, 256);
        noot_plugins::idle();
        self.controller.collect();
        sound.iter().step_by(2).copied().collect()
    }

    pub fn plugin(&self, module: Id) -> &Live {
        let handle = self.controller.instance(module).unwrap();
        unsafe { noot_plugins::live(handle.table, handle.ptr) }.unwrap()
    }
}

/// A module with the settings it comes with.
pub fn add(edit: &mut Edit, module: &ModuleTable) -> Id {
    let d = module.descriptor;
    let params = d.params.as_slice().iter().map(|param| param.default).collect();
    edit.add_module(d.id.as_str(), d.name.as_str(), params, 0, [0.0; 2])
}

/// A sine plugin whose pattern holds one note, linked to the output.
pub fn sine(rig: &mut Rig, plugin: &ModuleTable, step: i32) -> Id {
    sine_of(rig, plugin, step, None)
}

/// As `sine`, with the note so many cents beside its step.
pub fn sine_of(rig: &mut Rig, plugin: &ModuleTable, step: i32, tune: Option<i8>) -> Id {
    rig.edit(|e| {
        let sine = add(e, plugin);
        let out = e.add_module("noot.out", "Out", vec![0.0], 0, [0.0; 2]);
        e.add_link(LinkKind::Audio, (sine, 0), (out, 0)).unwrap();
        let pattern = e.add_pattern(sine, "Note", 16, 4, 1).unwrap();
        e.set_cells(pattern, 0, vec![(0, Cell { tune, note: Note::On(step), ..Default::default() })]).unwrap();
        e.change_module(sine, |m| m.pattern = Some(pattern)).unwrap();
        sine
    })
}

/// How many times a second the sound goes up through nothing.
pub fn pitch(sound: &[f32]) -> f64 {
    let ups = sound.windows(2).filter(|two| two[0] <= 0.0 && two[1] > 0.0).count();
    ups as f64 * RATE / sound.len() as f64
}

pub fn loudest(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |loudest, sample| loudest.max(sample.abs()))
}
