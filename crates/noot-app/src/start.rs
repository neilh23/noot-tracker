//! Starting a project: the templates, and the screen that offers them beside the projects
//! that were opened lately.

use crate::{Action, App, OUT, small_view};
use noot_doc::{ControllerKind, Corners, Curve, Document, Edit, Id, LinkKind, ParamRef, Way};

/// A ready-made project to start from.
pub struct Template {
    pub name: &'static str,
    pub about: &'static str,
    /// What is in it, a line for each thing.
    pub contents: &'static [&'static str],
    /// The kind and the name of each module it has besides the sound card output, and the
    /// preset of its kind that it is set as, if any. Each is wired to the output and given an
    /// empty pattern of four bars.
    pub modules: &'static [(&'static str, &'static str, &'static str)],
    /// For a template that is a chain, and is put together by itself: what is in each step of
    /// it, from the left to the right. It has no modules of the kind above.
    pub chain: &'static [&'static [&'static str]],
    pub tempo: f64,
}

pub const TEMPLATES: [Template; 4] = [
    Template {
        name: "Empty",
        about: "Only a sound card output. You add and link every module yourself.",
        contents: &["A sound card output, and nothing else"],
        modules: &[],
        chain: &[],
        tempo: 120.0,
    },
    Template {
        name: "Starter kit",
        about: "Drums, bass and a synth, already linked to the output.",
        contents: &[
            "A drum synth, a bass and a lead synth, linked to the sound card output",
            "One empty 4-bar pattern for each module, so you can start typing notes",
            "No plugins needed: everything is a built-in module",
        ],
        modules: &[("noot.drums", "Drums", ""), ("noot.synth", "Bass", "Bass"), ("noot.synth", "Synth", "Lead")],
        chain: &[],
        tempo: 124.0,
    },
    Template {
        name: "Tracker classic",
        about: "Eight sample players, as in an old tracker.",
        contents: &[
            "Eight sample players, linked to the sound card output",
            "One empty 4-bar pattern for each of them",
            "Each needs a sample: load one from its panel, or drag one onto it from the browser",
        ],
        modules: &[
            ("noot.sampler", "Track 1", ""),
            ("noot.sampler", "Track 2", ""),
            ("noot.sampler", "Track 3", ""),
            ("noot.sampler", "Track 4", ""),
            ("noot.sampler", "Track 5", ""),
            ("noot.sampler", "Track 6", ""),
            ("noot.sampler", "Track 7", ""),
            ("noot.sampler", "Track 8", ""),
        ],
        chain: &[],
        tempo: 125.0,
    },
    Template {
        name: "Loop station",
        about: "Record loops from the sound card and play them through effects.",
        contents: &[
            "The sound card input, a looper with eight slots, and a grid that sends each loop to four places",
            "Three chains of effects (an echo, a filter, a crusher) and a way past them, with a limiter at the end",
            "A view of the controller editor with buttons for the loops, the grid and the tempo (F9, then Perform)",
            "The first loop sets the tempo. It switches the sound card input on",
        ],
        modules: &[],
        chain: &[
            &["Sound in"],
            &["Looper"],
            &["Routing"],
            &["Dub echo", "Filter sweep", "Crushed"],
            &["Master"],
            &["Main out"],
        ],
        tempo: 120.0,
    },
];

/// The template that has nothing in it but the sound card output.
pub const EMPTY: usize = 0;
/// The template the start screen has chosen when it opens: the one that makes a sound at once.
const USUAL: usize = 1;
/// Where the sound card output goes on the floor. The other modules go to its left.
const OUT_AT: [f32; 2] = [640.0, 200.0];
/// How far apart the modules of a template are put, and how many go in a column.
const APART: [f32; 2] = [220.0, 150.0];
pub const COLUMN: usize = 4;

impl App {
    /// A new document with the modules of a template.
    pub(crate) fn template_project(&self, template: &Template, name: &str, beside: bool) -> Document {
        let mut edit = Edit::new(&Document::new(name));
        edit.set_project(name, template.tempo);
        edit.apply(noot_doc::Op::SetSamplesBeside(beside)).expect("a project can keep its samples either way");
        edit.set_block_display(self.settings.block_display).expect("a project can draw its blocks in any way");
        let out = edit.add_module(OUT, "Main out", vec![0.0], 0, OUT_AT);
        let columns = template.modules.len().div_ceil(COLUMN);
        let rows = template.modules.len().min(COLUMN);
        for (i, (kind, name, preset)) in template.modules.iter().enumerate() {
            let d = self.descriptor(kind).expect("a template is made of built-in modules");
            let params = self.preset_that_comes_with(kind, preset);
            let (column, row) = ((columns - 1 - i / COLUMN) as f32, (i % COLUMN) as f32 - (rows - 1) as f32 / 2.0);
            let at = [OUT_AT[0] - 520.0 - column * APART[0], OUT_AT[1] + row * APART[1]];
            let id = edit.add_module(kind, name, params, d.sample_slots as usize, at);
            edit.add_link(LinkKind::Audio, (id, 0), (out, 0)).expect("both modules were just added");
            let pattern = edit.add_pattern(id, "Pattern 1", 64, 4, 4).expect("the module was just added");
            let set_up = |m: &mut noot_doc::Module| (m.small, m.pattern) = (small_view(d), Some(pattern));
            edit.change_module(id, set_up).expect("the module was just added");
        }
        if !template.chain.is_empty() {
            self.loop_station(&mut edit, out).expect("it is made of built-in modules");
        }
        edit.finish("").0
    }

    /// The sound card input, through a looper and a routing matrix, into three groups of
    /// effects and past them, with a view to play it from.
    fn loop_station(&self, edit: &mut Edit, out: Id) -> Result<(), String> {
        let setting = |kind: &str, name: &str| {
            let params = self.descriptor(kind).map_or(&[][..], |d| d.params.as_slice());
            params.iter().position(|param| param.name.as_str() == name).expect("the module has this setting")
        };
        let add = |edit: &mut Edit, kind: &str, name: &str, at: [f32; 2], sets: &[(&str, f32)]| {
            let d = self.descriptor(kind).expect("a template is made of built-in modules");
            let mut params: Vec<f32> = d.params.as_slice().iter().map(|param| param.default).collect();
            sets.iter().for_each(|(name, value)| params[setting(kind, name)] = *value);
            let id = edit.add_module(kind, name, params, d.sample_slots as usize, at);
            edit.change_module(id, |m| m.small = small_view(d)).map(|()| id)
        };
        let input = add(edit, "noot.in", "Sound in", [-640.0, 200.0], &[])?;
        let looper = add(edit, "noot.looper", "Looper", [-420.0, 176.0], &[])?;
        let matrix = add(edit, "noot.matrix", "Routing", [-200.0, 176.0], &[])?;
        let audio =
            |edit: &mut Edit, from: (Id, usize), to: (Id, usize)| edit.add_link(LinkKind::Audio, from, to).map(|_| ());
        audio(edit, (input, 0), (looper, 0))?;
        // Every loop goes past the effects, along the last way, until it is sent to one.
        let squares = self.descriptor("noot.matrix").map_or(0, |d| d.params.as_slice().len());
        let ways = self.descriptor("noot.matrix").map_or(1, |d| d.outputs.as_slice().len());
        edit.change_module(matrix, |m| {
            m.params = (0..squares).map(|square| if square % ways == ways - 1 { 100.0 } else { 0.0 }).collect();
        })?;
        for slot in 0..squares / ways {
            audio(edit, (looper, slot), (matrix, slot))?;
        }
        edit.change_module(out, |m| m.pos = [900.0, 200.0])?;
        let master = add(edit, "noot.limiter", "Master", [680.0, 200.0], &[])?;
        audio(edit, (master, 0), (out, 0))?;
        audio(edit, (matrix, ways - 1), (master, 0))?;

        let echo = add(edit, "noot.delay", "Echo", [20.0, 0.0], &[("feedback", 0.6), ("mix", 0.5), ("dub", 1.0)])?;
        // Three quarters of a beat, whatever the tempo.
        edit.change_module(echo, |m| _ = m.beats.insert(setting("noot.delay", "time"), 0.75))?;
        let echo_end = add(edit, "noot.limiter", "Echo limiter", [220.0, 0.0], &[])?;
        let filter = add(edit, "noot.filter", "Sweep", [20.0, 180.0], &[("resonance", 0.4)])?;
        let drive = add(edit, "noot.overdrive", "Drive", [220.0, 180.0], &[("drive", 0.2), ("volume", -3.0)])?;
        let crush = add(edit, "noot.crusher", "Crush", [20.0, 360.0], &[("bits", 6.0), ("rate", 8000.0)])?;
        let crush_end = add(edit, "noot.filter", "Crush tone", [220.0, 360.0], &[("cutoff", 6000.0)])?;
        let chains = [("Dub echo", echo, echo_end), ("Filter sweep", filter, drive), ("Crushed", crush, crush_end)];
        for (way, (name, first, last)) in chains.into_iter().enumerate() {
            audio(edit, (matrix, way), (first, 0))?;
            audio(edit, (first, 0), (last, 0))?;
            audio(edit, (last, 0), (master, 0))?;
            edit.add_group(name, &[first, last])?;
        }

        let desk = edit.add_desk("Loop station");
        let tempo = [220.0, 132.0];
        edit.add_controller(desk, "Loops", [20.0, 20.0], [700.0, 260.0], ControllerKind::Loops(looper))?;
        edit.add_controller(desk, "Where each loop goes", [20.0, 300.0], [480.0, 260.0], ControllerKind::Grid(matrix))?;
        edit.add_controller(desk, "Tempo", [740.0, 20.0], tempo, ControllerKind::Tempo)?;
        let of = |module: Id, kind: &str, name: &str| ParamRef { module, param: setting(kind, name) };
        let about = |kind: &str, name: &str| &self.descriptor(kind).unwrap().params.as_slice()[setting(kind, name)];
        let knobs = [
            ("Echo feedback", echo, "noot.delay", "feedback"),
            ("Echo mix", echo, "noot.delay", "mix"),
            ("Crush bits", crush, "noot.crusher", "bits"),
            ("Crush rate", crush, "noot.crusher", "rate"),
        ];
        for (n, (name, module, kind, param)) in knobs.into_iter().enumerate() {
            let (from, to) = (about(kind, param).min, about(kind, param).max);
            let way = Way { target: of(module, kind, param), from, to, curve: Curve::Linear };
            let pos = [520.0 + (n / 2) as f32 * 132.0, 300.0 + (n % 2) as f32 * 134.0];
            edit.add_controller(desk, name, pos, [120.0, 126.0], ControllerKind::Knob(way))?;
        }
        // Across is the cutoff, and up is the resonance.
        let sets = vec![
            Corners { target: of(filter, "noot.filter", "cutoff"), values: [80.0, 8000.0, 80.0, 8000.0] },
            Corners { target: of(filter, "noot.filter", "resonance"), values: [0.9, 0.9, 0.0, 0.0] },
        ];
        let sweep = ControllerKind::Viewport { sets, curves: [Curve::Linear; 2], at: [0.5, 0.5] };
        edit.add_controller(desk, "Filter sweep", [784.0, 300.0], [292.0, 260.0], sweep)?;
        edit.add_controller(desk, "Master", [980.0, 20.0], [96.0, 260.0], ControllerKind::Meter(master))?;
        Ok(())
    }

    pub(crate) fn start_action(&mut self, action: Action) {
        use Action::*;
        match action {
            New => self.view.start = Some(USUAL),
            CloseStart => self.view.start = None,
            ChooseTemplate(template) => self.view.start = Some(template.min(TEMPLATES.len() - 1)),
            CreateProject { template, name, beside } => {
                let name = if name.trim().is_empty() { "Untitled" } else { name.trim() };
                let doc = self.template_project(&TEMPLATES[template.min(TEMPLATES.len() - 1)], name, beside);
                self.load(doc, None);
                let input = self.doc.modules.iter().find(|m| m.kind == noot_engine::IN).map(|m| m.id);
                input.into_iter().for_each(|input| self.input_was_added(input));
            }
            SetStartAtLaunch(show) => {
                self.settings.skip_start = !show;
                self.save_settings();
            }
            _ => {}
        }
    }
}
