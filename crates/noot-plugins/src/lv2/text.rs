//! What an LV2 plugin says about itself. It is written in Turtle, in text files beside the
//! plugin: `manifest.ttl` names the others.

use noot_module_api::group;
use oxrdf::{NamedOrBlankNode, Term};
use oxttl::TurtleParser;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const A: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const VALUE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#value";
const SEE_ALSO: &str = "http://www.w3.org/2000/01/rdf-schema#seeAlso";
const LABEL: &str = "http://www.w3.org/2000/01/rdf-schema#label";
const NAME: &str = "http://usefulinc.com/ns/doap#name";
const MAINTAINER: &str = "http://usefulinc.com/ns/doap#maintainer";
const DEVELOPER: &str = "http://usefulinc.com/ns/doap#developer";
const PERSON: &str = "http://xmlns.com/foaf/0.1/name";

/// Names that start with `lv2:`, `atom:` and so on in the files.
macro_rules! lv2 {
    ($name:literal) => {
        concat!("http://lv2plug.in/ns/lv2core#", $name)
    };
}
macro_rules! atom {
    ($name:literal) => {
        concat!("http://lv2plug.in/ns/ext/atom#", $name)
    };
}
macro_rules! props {
    ($name:literal) => {
        concat!("http://lv2plug.in/ns/ext/port-props#", $name)
    };
}
macro_rules! ui {
    ($name:literal) => {
        concat!("http://lv2plug.in/ns/extensions/ui#", $name)
    };
}
macro_rules! units {
    ($name:literal) => {
        concat!("http://lv2plug.in/ns/extensions/units#", $name)
    };
}

/// The facts of a set of files: for each thing, what is said of it.
#[derive(Default)]
struct Facts(HashMap<String, Vec<(String, Object)>>);

#[derive(Clone, Debug)]
struct Object {
    text: String,
    /// It is words in a language, and not in English.
    foreign: bool,
}

impl Facts {
    fn read(&mut self, path: &Path, number: usize) -> Result<(), String> {
        let name = || path.file_name().unwrap_or_default().to_string_lossy();
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", name()))?;
        let parser = TurtleParser::new().with_base_iri(uri_of(path)).map_err(|e| e.to_string())?;
        for fact in parser.for_slice(&bytes) {
            let fact = fact.map_err(|e| format!("{}: {e}", name()))?;
            // A thing without a name of its own has one in its file only.
            let local = |id: &str| format!("{number}:{id}");
            let subject = match fact.subject {
                NamedOrBlankNode::NamedNode(named) => named.into_string(),
                NamedOrBlankNode::BlankNode(blank) => local(blank.as_str()),
            };
            let (text, foreign) = match fact.object {
                Term::NamedNode(named) => (named.into_string(), false),
                Term::BlankNode(blank) => (local(blank.as_str()), false),
                Term::Literal(literal) => {
                    let foreign = literal.language().is_some_and(|language| !language.starts_with("en"));
                    (literal.value().to_string(), foreign)
                }
            };
            self.0.entry(subject).or_default().push((fact.predicate.into_string(), Object { text, foreign }));
        }
        Ok(())
    }

    fn all<'a>(&'a self, thing: &str, what: &'a str) -> impl Iterator<Item = &'a Object> {
        self.0
            .get(thing)
            .into_iter()
            .flatten()
            .filter(move |(predicate, _)| predicate == what)
            .map(|(_, object)| object)
    }

    fn one<'a>(&'a self, thing: &str, what: &'a str) -> Option<&'a str> {
        let best = self.all(thing, what).min_by_key(|object| object.foreign)?;
        Some(&best.text)
    }

    fn says(&self, thing: &str, what: &str, object: &str) -> bool {
        self.all(thing, what).any(|said| said.text == object)
    }

    fn number(&self, thing: &str, what: &str) -> Option<f32> {
        let text = self.one(thing, what)?;
        match text {
            "true" => Some(1.0),
            "false" => Some(0.0),
            text => text.parse().ok(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Audio,
    Control,
    /// A voltage, as of a modular synth: it is left alone.
    Cv,
    /// Notes and messages.
    Events,
    Other,
}

#[derive(Clone, Debug)]
pub struct Port {
    pub name: String,
    pub symbol: String,
    pub input: bool,
    pub kind: Kind,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub on_or_off: bool,
    pub whole: bool,
    /// It goes back to its default by itself.
    pub button: bool,
    /// The values that have a name.
    pub points: Vec<(f32, String)>,
    /// Only these are to be chosen.
    pub points_only: bool,
    pub unit: Option<String>,
    /// What the program sets by itself: a name of LV2, as `lv2:enabled`.
    pub stands_for: Option<String>,
    pub hidden: bool,
    pub tells_latency: bool,
    pub side_chain: bool,
    pub may_be_left_open: bool,
    pub takes_notes: bool,
    /// How many bytes of events it wants room for.
    pub room: usize,
}

#[derive(Clone, Debug)]
pub struct Screen {
    pub uri: String,
    pub binary: PathBuf,
    /// It shows a window of its own, and is not put into one of ours.
    pub in_its_own: bool,
    pub needs: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Said {
    pub uri: String,
    pub name: String,
    pub maker: String,
    pub group: u32,
    pub binary: PathBuf,
    pub needs: Vec<String>,
    pub ports: Vec<Port>,
    pub screen: Option<Screen>,
}

/// The address of a file: `file:///usr/lib/lv2/x.lv2/x.ttl`.
fn uri_of(path: &Path) -> String {
    let mut uri = String::from("file://");
    for byte in path.as_os_str().as_encoded_bytes() {
        match byte {
            b'/' | b'.' | b'-' | b'_' | b'~' => uri.push(*byte as char),
            byte if byte.is_ascii_alphanumeric() => uri.push(*byte as char),
            byte => uri += &format!("%{byte:02X}"),
        }
    }
    uri
}

fn path_of(uri: &str) -> Option<PathBuf> {
    let mut bytes = uri.strip_prefix("file://")?.bytes();
    let mut path = Vec::new();
    while let Some(byte) = bytes.next() {
        path.push(match byte {
            b'%' => u8::from_str_radix(&String::from_utf8(vec![bytes.next()?, bytes.next()?]).ok()?, 16).ok()?,
            byte => byte,
        });
    }
    Some(PathBuf::from(String::from_utf8(path).ok()?))
}

/// The plugins of a bundle: a folder whose name ends with `.lv2`.
pub fn read(bundle: &Path) -> Result<Vec<Said>, String> {
    let mut facts = Facts::default();
    facts.read(&bundle.join("manifest.ttl"), 0)?;
    let things: Vec<String> = facts.0.keys().cloned().collect();
    let is = |facts: &Facts, thing: &str| facts.says(thing, A, lv2!("Plugin"));
    let plugins: Vec<String> = things.into_iter().filter(|thing| is(&facts, thing)).collect();
    let also = |facts: &Facts, thing: &str| facts.all(thing, SEE_ALSO).filter_map(|at| path_of(&at.text)).collect();
    let mut read: Vec<PathBuf> = Vec::new();
    for plugin in &plugins {
        let files: Vec<PathBuf> = also(&facts, plugin);
        for file in files {
            if !read.contains(&file) {
                read.push(file.clone());
                facts.read(&file, read.len())?;
            }
        }
        // What is said of its window can be in a file of its own.
        let screens: Vec<String> = facts.all(plugin, ui!("ui")).map(|screen| screen.text.clone()).collect();
        let files: Vec<PathBuf> = screens.iter().flat_map(|screen| -> Vec<PathBuf> { also(&facts, screen) }).collect();
        for file in files {
            if !read.contains(&file) && file.is_file() {
                read.push(file.clone());
                facts.read(&file, read.len())?;
            }
        }
    }
    let mut said: Vec<Said> = plugins.iter().map(|plugin| facts.plugin(plugin)).collect::<Result<_, _>>()?;
    said.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(said)
}

impl Facts {
    fn plugin(&self, uri: &str) -> Result<Said, String> {
        let name = self.one(uri, NAME).unwrap_or(uri).to_string();
        let binary = self.one(uri, lv2!("binary")).and_then(path_of);
        let binary = binary.ok_or_else(|| format!("it does not say in which file {name} is"))?;
        let mut ports: Vec<(usize, Port)> = Vec::new();
        for port in self.all(uri, lv2!("port")) {
            let index = self.one(&port.text, lv2!("index")).and_then(|index| index.parse().ok());
            let index = index.ok_or_else(|| format!("a port of {name} has no number"))?;
            ports.push((index, self.port(&port.text)));
        }
        ports.sort_by_key(|(index, _)| *index);
        if ports.iter().enumerate().any(|(place, (index, _))| place != *index) {
            return Err(format!("the ports of {name} are not numbered one after another"));
        }
        let maker = [MAINTAINER, DEVELOPER].into_iter().find_map(|who| self.one(self.one(uri, who)?, PERSON));
        // Some give the maker with the project that the plugin belongs to.
        let of_project = || {
            let project = self.one(uri, lv2!("project"))?;
            [MAINTAINER, DEVELOPER].into_iter().find_map(|who| self.one(self.one(project, who)?, PERSON))
        };
        Ok(Said {
            uri: uri.into(),
            maker: maker.or_else(of_project).unwrap_or_default().into(),
            group: self.group(uri),
            binary,
            needs: self.all(uri, lv2!("requiredFeature")).map(|feature| feature.text.clone()).collect(),
            ports: ports.into_iter().map(|(_, port)| port).collect(),
            screen: self.screen(uri),
            name,
        })
    }

    fn port(&self, port: &str) -> Port {
        let is = |class: &str| self.says(port, A, class);
        let has = |property: &str| self.says(port, lv2!("portProperty"), property);
        let kind = match () {
            _ if is(lv2!("AudioPort")) => Kind::Audio,
            _ if is(lv2!("ControlPort")) => Kind::Control,
            _ if is(lv2!("CVPort")) => Kind::Cv,
            _ if is(atom!("AtomPort")) => Kind::Events,
            _ => Kind::Other,
        };
        let point =
            |point: &Object| Some((self.number(&point.text, VALUE)?, self.one(&point.text, LABEL)?.to_string()));
        let mut points: Vec<(f32, String)> = self.all(port, lv2!("scalePoint")).filter_map(point).collect();
        points.sort_by(|(a, _), (b, _)| a.total_cmp(b));
        // A limit that is a share of the sample rate is for 48 kHz here.
        let scale = if has(lv2!("sampleRate")) { 48_000.0 } else { 1.0 };
        let number = |what| self.number(port, what).map(|number| number * scale);
        let min = number(lv2!("minimum")).unwrap_or(0.0);
        let max = number(lv2!("maximum")).filter(|max| *max > min).unwrap_or(min + 1.0);
        let symbol = self.one(port, lv2!("symbol")).unwrap_or_default().to_string();
        Port {
            name: self.one(port, lv2!("name")).map_or_else(|| symbol.clone(), String::from),
            symbol,
            input: is(lv2!("InputPort")),
            kind,
            min,
            max,
            default: number(lv2!("default")).unwrap_or(min).clamp(min, max),
            on_or_off: has(lv2!("toggled")),
            whole: has(lv2!("integer")),
            button: has(props!("trigger")),
            points_only: has(lv2!("enumeration")),
            points,
            unit: self.one(port, units!("unit")).and_then(|unit| self.unit(unit)),
            stands_for: self.one(port, lv2!("designation")).map(String::from),
            hidden: has(props!("notOnGUI")),
            tells_latency: has(lv2!("reportsLatency")),
            side_chain: has(lv2!("isSideChain")),
            may_be_left_open: has(lv2!("connectionOptional")),
            takes_notes: self.says(port, atom!("supports"), super::raw::MIDI_EVENT),
            room: self.number(port, "http://lv2plug.in/ns/ext/resize-port#minimumSize").unwrap_or(0.0) as usize,
        }
    }

    fn unit(&self, unit: &str) -> Option<String> {
        if let Some(symbol) = self.one(unit, units!("symbol")) {
            return Some(symbol.into());
        }
        let known = [
            ("bar", "bars"),
            ("beat", "beats"),
            ("bpm", "BPM"),
            ("cent", "ct"),
            ("cm", "cm"),
            ("db", "dB"),
            ("degree", "deg"),
            ("frame", "frames"),
            ("hz", "Hz"),
            ("khz", "kHz"),
            ("m", "m"),
            ("mhz", "MHz"),
            ("min", "min"),
            ("ms", "ms"),
            ("oct", "oct"),
            ("pc", "%"),
            ("s", "s"),
            ("semitone12TET", "semi"),
        ];
        let name = unit.strip_prefix("http://lv2plug.in/ns/extensions/units#")?;
        known.iter().find(|(known, _)| *known == name).map(|(_, symbol)| symbol.to_string())
    }

    fn group(&self, plugin: &str) -> u32 {
        let is = |names: &[&str]| {
            let name = |class: &Object| class.text.strip_prefix("http://lv2plug.in/ns/lv2core#").map(String::from);
            self.all(plugin, A).filter_map(name).any(|class| names.contains(&class.as_str()))
        };
        match () {
            _ if is(&["MIDIPlugin"]) => group::NOTES,
            _ if is(&["InstrumentPlugin", "GeneratorPlugin", "OscillatorPlugin", "ConstantPlugin"]) => group::SOURCE,
            _ if is(&["DelayPlugin", "ReverbPlugin"]) => group::DELAY_AND_REVERB,
            _ if is(&["DistortionPlugin", "WaveshaperPlugin", "SimulatorPlugin"]) => group::DRIVE,
            _ if is(&["EQPlugin", "MultiEQPlugin", "ParaEQPlugin", "FilterPlugin", "LowpassPlugin"])
                || is(&["HighpassPlugin", "BandpassPlugin", "CombPlugin", "AllpassPlugin"]) =>
            {
                group::EQ_AND_FILTER
            }
            _ if is(&["CompressorPlugin", "LimiterPlugin", "GatePlugin", "ExpanderPlugin", "DynamicsPlugin"])
                || is(&["EnvelopePlugin"]) =>
            {
                group::DYNAMICS
            }
            _ if is(&["ModulatorPlugin", "ChorusPlugin", "FlangerPlugin", "PhaserPlugin", "PitchPlugin"])
                || is(&["SpectralPlugin"]) =>
            {
                group::MODULATION
            }
            _ => group::UTILITY,
        }
    }

    /// The window of a plugin that this program can show.
    fn screen(&self, plugin: &str) -> Option<Screen> {
        let screen = |uri: &Object| {
            let uri = &uri.text;
            let in_ours = self.says(uri, A, ui!("X11UI"));
            let by_itself = self.says(uri, lv2!("extensionData"), ui!("showInterface"));
            let binary = self.one(uri, ui!("binary")).or_else(|| self.one(uri, lv2!("binary"))).and_then(path_of)?;
            (in_ours || by_itself).then(|| Screen {
                uri: uri.clone(),
                binary,
                in_its_own: !in_ours,
                needs: self.all(uri, lv2!("requiredFeature")).map(|feature| feature.text.clone()).collect(),
            })
        };
        self.all(plugin, ui!("ui")).filter_map(screen).min_by_key(|screen| screen.in_its_own)
    }
}
