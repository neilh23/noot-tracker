//! `docs/REFERENCE.md` is written from what the program knows: every module with its settings
//! and its effects, and every command with its key. Of a module that has more than one
//! version, it has the newest. To write it again after a change:
//!
//! ```sh
//! WRITE_REFERENCE=1 cargo test -p noot-app --test reference
//! ```

mod common;

use noot_app::{COMMANDS, Context, MODULE_GROUPS, effects_of_the_program, group_of, show_value};
use noot_modules::MODULES;
use std::fmt::Write;

/// A cell of a table: a `|` in it would end the cell.
fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

fn modules(page: &mut String) {
    let app = common::Studio::new().app;
    let newest = MODULES.iter().filter(|table| app.is_newest(table.descriptor.id.as_str()));
    for (at, (_, heading)) in MODULE_GROUPS.iter().enumerate() {
        writeln!(page, "### {heading}\n").unwrap();
        for table in newest.clone().filter(|table| group_of(table) == at) {
            let d = table.descriptor;
            writeln!(page, "#### {}\n", d.name.as_str()).unwrap();
            let about = table.help.about.as_str();
            if !about.is_empty() {
                writeln!(page, "{about}\n").unwrap();
            }
            let ports = |ports: &[noot_module_api::Port]| match ports {
                [] => "none".to_string(),
                ports => ports.iter().map(|port| port.name.as_str()).collect::<Vec<_>>().join(", "),
            };
            let (inputs, outputs) = (ports(d.inputs.as_slice()), ports(d.outputs.as_slice()));
            write!(page, "Inputs: {inputs}. Outputs: {outputs}.").unwrap();
            match d.sample_slots {
                0 => writeln!(page, "\n").unwrap(),
                1 => writeln!(page, " One sample slot.\n").unwrap(),
                slots => writeln!(page, " {slots} sample slots.\n").unwrap(),
            }
            let params = d.params.as_slice();
            if !params.is_empty() {
                writeln!(page, "| Setting | Values | What it does |\n|---|---|---|").unwrap();
            }
            for (i, param) in params.iter().enumerate() {
                let values = match param.labels.as_slice() {
                    [] => format!("{} to {}", show_value(param, param.min), show_value(param, param.max)),
                    labels => labels.iter().map(|label| label.as_str()).collect::<Vec<_>>().join(", "),
                };
                let does = table.help.params.as_slice().get(i).map_or("", |line| line.as_str());
                writeln!(page, "| {} | {} | {} |", cell(param.name.as_str()), cell(&values), cell(does)).unwrap();
            }
            if !params.is_empty() {
                writeln!(page).unwrap();
            }
            let effects = table.listing.effects.as_slice();
            if !effects.is_empty() {
                writeln!(page, "| Effect | Name | What it does, and what its number means |\n|---|---|---|").unwrap();
                for effect in effects {
                    let letter = char::from_u32(effect.letter).unwrap();
                    writeln!(page, "| `{letter}` | {} | {} |", cell(effect.name.as_str()), cell(effect.about.as_str()))
                        .unwrap();
                }
                writeln!(page).unwrap();
            }
        }
    }
}

fn commands(page: &mut String) {
    let places = [
        (Context::Anywhere, "Everywhere"),
        (Context::Modules, "Module editor"),
        (Context::Mixer, "Module editor, mixer view"),
        (Context::Sample, "Sample editor"),
        (Context::Pattern, "Pattern editor"),
        (Context::NoteColumn, "Pattern editor, with the cursor on a note"),
        (Context::Song, "Song editor"),
        (Context::Launcher, "Song editor, launcher view"),
        (Context::Controllers, "Controller editor"),
    ];
    for (context, heading) in places {
        writeln!(page, "### {heading}\n\n| Command | Key | What it does |\n|---|---|---|").unwrap();
        for command in COMMANDS.iter().filter(|command| command.context == context) {
            let key = if command.key.is_empty() { String::new() } else { format!("`{}`", command.key) };
            writeln!(page, "| {} | {key} | {} |", cell(command.name), cell(command.help)).unwrap();
        }
        writeln!(page).unwrap();
    }
}

fn reference() -> String {
    let mut page = String::from(
        "# Reference\n\n\
         This page is written by the program from its own lists, so it is never out of step with \
         it: `WRITE_REFERENCE=1 cargo test -p noot-app --test reference` writes it again. For how \
         to use the program, see the [manual](MANUAL.md).\n\n\
         - [Modules](#modules): every module that comes with the program, by the group it is \
         listed in under \"+ Add module\", with its settings and the effects it adds to the effect \
         column.\n\
         - [Effects for every module](#effects-for-every-module)\n\
         - [Commands and keys](#commands-and-keys)\n\n\
         ## Modules\n\n",
    );
    modules(&mut page);
    page.push_str(
        "## Effects for every module\n\n\
         These go in an effect column of a pattern, whatever module plays it: a letter and a \
         number of two digits in hexadecimal. The effects that a module adds are listed with the \
         module.\n\n\
         | Effect | Name | What it does, and what its number means |\n|---|---|---|\n",
    );
    for (letter, name, about) in effects_of_the_program() {
        writeln!(page, "| `{letter}` | {name} | {} |", cell(about)).unwrap();
    }
    page.push_str(
        "\n## Commands and keys\n\n\
         Every command can be found by its name with Ctrl+K. A key can be changed on the Settings \
         tab: these are the keys that the program starts with. The note keys (Z to M and Q to I) \
         are not commands and are not listed.\n\n",
    );
    commands(&mut page);
    page
}

#[test]
fn the_reference_of_the_manual_says_what_the_program_knows() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/REFERENCE.md");
    let now = reference();
    if std::env::var_os("WRITE_REFERENCE").is_some() {
        std::fs::write(path, &now).unwrap();
    }
    let kept = std::fs::read_to_string(path).unwrap_or_default();
    assert!(kept == now, "docs/REFERENCE.md is out of date: run this test with WRITE_REFERENCE=1 to write it again");
}

#[test]
fn every_command_has_a_place_in_the_reference() {
    let listed = reference();
    for command in COMMANDS {
        assert!(listed.contains(&format!("| {} |", cell(command.name))), "{} is not listed", command.name);
    }
}
