//! The versions of a module. A module that changed in a way that changes old songs is kept
//! as it was, and the changed one is a new version beside it. `design/MODULE_VERSIONS.md`
//! says how.

use crate::{App, small_view};
use noot_doc::Id;
use noot_module_api::{Descriptor, ModuleTable, Param};

/// The module that a kind is a version of: the kind without the number that it ends in.
/// `noot.piano.v1` is a version of `noot.piano`.
fn module_of(kind: &str) -> &str {
    if numbered(kind).is_some() { kind.rsplit_once(".v").map_or(kind, |(module, _)| module) } else { kind }
}

/// The number that a kind ends in: 1 for `noot.piano.v1`. None for a kind that ends in none,
/// and for a plugin, which has no versions here.
fn numbered(kind: &str) -> Option<usize> {
    let (_, number) = kind.rsplit_once(".v").filter(|_| !noot_plugins::is_plugin(kind))?;
    let digits = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
    number.parse().ok().filter(|number| digits && *number > 0)
}

/// The modules that have more than one version among these kinds: the kinds of each, from
/// version 1 up. A kind that ends in a number is that version. The kind of a module that
/// ends in none is the version whose number no other has: with `noot.piano.v1` there,
/// `noot.piano` is version 2.
pub(crate) fn families(kinds: &[&'static ModuleTable]) -> Vec<Vec<&'static str>> {
    let ids = || kinds.iter().map(|kind| kind.descriptor.id.as_str());
    let mut families: Vec<Vec<&'static str>> = Vec::new();
    for kind in ids().filter(|kind| numbered(kind).is_some()) {
        if families.iter().any(|versions| versions.contains(&kind)) {
            continue;
        }
        let mut versions: Vec<&'static str> = ids().filter(|other| module_of(other) == module_of(kind)).collect();
        if versions.len() > 1 {
            let free = (1..).find(|number| !versions.iter().any(|kind| numbered(kind) == Some(*number))).unwrap();
            versions.sort_by_key(|kind| numbered(kind).unwrap_or(free));
            families.push(versions);
        }
    }
    families
}

/// Where each setting of one version is in another: the first setting there that has the
/// same name, range, unit, curve and positions, and that no earlier setting took. None for
/// a setting that the other version does not have.
fn same_settings(from: &Descriptor, to: &Descriptor) -> Vec<Option<usize>> {
    let labels = |param: &Param| param.labels.as_slice().iter().map(|label| label.as_str()).collect::<Vec<_>>();
    let alike = |a: &Param, b: &Param| {
        (a.name.as_str(), a.unit.as_str(), a.min, a.max, a.curve)
            == (b.name.as_str(), b.unit.as_str(), b.min, b.max, b.curve)
            && labels(a) == labels(b)
    };
    let mut taken = vec![false; to.params.as_slice().len()];
    let place = |param: &Param| {
        let free = to.params.as_slice().iter().enumerate().position(|(at, other)| !taken[at] && alike(param, other))?;
        taken[free] = true;
        Some(free)
    };
    from.params.as_slice().iter().map(place).collect()
}

impl App {
    /// The kinds that are the versions of one module, from version 1 up, where `kind` is one
    /// of them. Empty for a module that has one version.
    pub fn versions(&self, kind: &str) -> &[&'static str] {
        self.versions.iter().find(|versions| versions.contains(&kind)).map_or(&[], |versions| &versions[..])
    }

    /// Which version of its module a kind is, and how many versions the module has. None for
    /// a module that has one version.
    pub fn version(&self, kind: &str) -> Option<(usize, usize)> {
        let versions = self.versions(kind);
        Some((versions.iter().position(|version| *version == kind)? + 1, versions.len()))
    }

    /// No newer version of its module is there.
    pub fn is_newest(&self, kind: &str) -> bool {
        self.version(kind).is_none_or(|(number, of)| number == of)
    }

    /// Makes a module another version of itself. A setting that both versions have keeps
    /// its value, and what points at it points at it still. The other settings are as in a
    /// new module.
    pub(crate) fn use_version(&mut self, id: Id, kind: &str) {
        let Some(module) = self.doc.module(id).cloned() else { return };
        let descriptors = (self.descriptor(&module.kind), self.descriptor(kind));
        let (Some(from), Some(to), Some((number, _))) = (descriptors.0, descriptors.1, self.version(kind)) else {
            return;
        };
        if module.kind == kind || !self.versions(kind).contains(&module.kind.as_str()) {
            return;
        }
        let moved = same_settings(from, to);
        let mut params: Vec<f32> = to.params.as_slice().iter().map(|param| param.default).collect();
        for (old, new) in moved.iter().enumerate() {
            if let (Some(new), Some(value)) = (new, module.params.get(old)) {
                params[*new] = *value;
            }
        }
        let ports = [to.inputs.as_slice().len(), to.outputs.as_slice().len()];
        let knobs = small_view(to);
        let changed = self.edit(&format!("Use version {number} of {}", module.name), |e| {
            e.use_kind(id, kind, params, to.sample_slots as usize, ports, &moved)?;
            // A box with no knob left gets the knobs of a new module.
            e.change_module(id, |module| {
                if module.small.is_empty() {
                    module.small = knobs;
                }
            })
        });
        if changed {
            let kept = moved.iter().flatten().count();
            self.status = match kept {
                0 => format!("{} is now version {number}, with the settings of a new module", module.name),
                1 => format!("{} is now version {number}. 1 of its settings kept its value", module.name),
                _ => format!("{} is now version {number}. {kept} of its settings kept their values", module.name),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_can_end_in_the_number_of_its_version() {
        assert_eq!((numbered("noot.piano.v1"), numbered("noot.piano.v12")), (Some(1), Some(12)));
        assert_eq!((module_of("noot.piano.v1"), module_of("noot.piano")), ("noot.piano", "noot.piano"));
        // These end in no number of a version. The kind of a plugin is the name its maker
        // gave it, so what it ends in says nothing.
        let none =
            ["noot.piano", "noot.piano.v", "noot.piano.v0", "noot.piano.v+1", "noot.piano.v1b", "clap:maker.synth.v2"];
        for kind in none {
            assert_eq!((numbered(kind), module_of(kind)), (None, kind));
        }
    }
}
