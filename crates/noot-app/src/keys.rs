//! The keys of the commands as the user has set them, the search over everything that can
//! be done, the help pages of the modules, and how the program is shown: the help area,
//! tooltips, text weight and size.

use crate::{Action, App, COMMANDS, Command, Context, Selected, Tab, show_value};
use serde::{Deserialize, Serialize};

/// How much room the help area takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum HelpSize {
    Hidden,
    /// One line: the keys that are used most where the user is.
    #[default]
    Strip,
    /// Every key that works where the user is, each with what it does.
    Panel,
}

/// The sizes the whole program can be shown at, in percent.
pub const SCALES: [u32; 5] = [90, 100, 110, 125, 150];

/// Something the command search found.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub name: String,
    pub help: String,
    /// Where it works: "Pattern editor".
    pub place: &'static str,
    /// Empty if it has no key.
    pub key: String,
    /// It can be done where the user is now.
    pub here: bool,
    pub action: Action,
}

/// The help page of a kind of module.
#[derive(Clone, Debug, PartialEq)]
pub struct HelpPage {
    pub name: String,
    /// What the module is for.
    pub about: String,
    pub settings: Vec<HelpSetting>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HelpSetting {
    pub name: String,
    /// The values it can have: "20 Hz to 20.00 kHz", or the positions of a switch.
    pub range: String,
    /// What it does. Empty if the module does not say.
    pub does: String,
}

impl Context {
    /// Where the commands of this context work, in words.
    pub fn place(self) -> &'static str {
        match self {
            Context::Anywhere => "Anywhere",
            Context::Modules => "Module editor",
            Context::Mixer => "Mixer",
            Context::Sample => "Sample editor",
            Context::Pattern | Context::NoteColumn => "Pattern editor",
            Context::Song => "Song editor",
            Context::Launcher => "Launcher",
            Context::Controllers => "Controller editor",
        }
    }
}

impl App {
    /// The key a command has: the one the user gave it, or else the one it came with.
    /// Empty if it has none.
    pub fn key_of(&self, command: &Command) -> &str {
        self.settings.keys.get(command.id).map_or(command.key, String::as_str)
    }

    /// How big the whole program is shown: 1.25 for 125 %.
    pub fn scale(&self) -> f32 {
        if SCALES.contains(&self.settings.scale) { self.settings.scale as f32 / 100.0 } else { 1.0 }
    }

    pub(crate) fn keys_action(&mut self, action: Action) {
        use Action::*;
        match action {
            SetKey { command, key } => self.set_key(command, key),
            ResetKeys => {
                self.settings.keys.clear();
                self.status = "Every command has the key it came with".into();
            }
            // Where the user has got to is not a setting.
            ShowHelpPage(kind) => return self.view.help_page = kind.filter(|kind| self.descriptor(kind).is_some()),
            HelpForSelected => {
                let Selected::Module(id) = self.view.selected else {
                    return self.status = "Select a module to see its help page".into();
                };
                return self.view.help_page = self.doc.module(id).map(|module| module.kind.clone());
            }
            ShowSearch(open) => return self.view.searching = open,
            ToggleFullScreen => return self.view.full_screen = !self.view.full_screen,
            SetHelp(size) => self.settings.help = size,
            CycleHelp => {
                self.settings.help = match self.settings.help {
                    HelpSize::Strip => HelpSize::Panel,
                    HelpSize::Panel => HelpSize::Hidden,
                    HelpSize::Hidden => HelpSize::Strip,
                };
                if self.settings.help == HelpSize::Hidden {
                    let key = COMMANDS.iter().find(|c| c.action == CycleHelp).map(|c| self.key_of(c).to_string());
                    self.status = format!("The help area is hidden. {} shows it again", key.unwrap_or_default());
                }
            }
            SetTooltips(shown) => self.settings.no_tooltips = !shown,
            SetHeavierText(heavier) => self.settings.heavier_text = heavier,
            SetScale(percent) if SCALES.contains(&percent) => self.settings.scale = percent,
            _ => return,
        }
        self.save_settings();
    }

    /// Gives a command a key, or none with an empty one. Another command that had the key
    /// in the same place loses it.
    fn set_key(&mut self, id: &'static str, key: String) {
        let Some(command) = COMMANDS.iter().find(|c| c.id == id) else { return };
        let had_it: Vec<&Command> = COMMANDS
            .iter()
            .filter(|other| other.id != id && other.context == command.context)
            .filter(|other| !key.is_empty() && self.key_of(other) == key)
            .collect();
        for other in &had_it {
            self.settings.keys.insert(other.id.into(), String::new());
        }
        if key == command.key {
            self.settings.keys.remove(id);
        } else {
            self.settings.keys.insert(id.into(), key.clone());
        }
        let now = if key.is_empty() {
            format!("{} has no key now", command.name)
        } else {
            format!("{key} is {}", command.name)
        };
        self.status = match had_it.first() {
            Some(other) => format!("{now}. {} has no key now", other.name),
            None => now,
        };
    }

    /// Everything that can be done whose name or help has every one of these words in it.
    /// What can be done where the user is now comes first.
    pub fn search(&self, words: &str) -> Vec<Found> {
        let words: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
        let wanted = |name: &str, help: &str| {
            let text = format!("{name} {help}").to_lowercase();
            words.iter().all(|word| text.contains(word))
        };
        let here: Vec<&str> = self.commands().map(|c| c.id).collect();
        let commands = COMMANDS.iter().filter(|c| wanted(c.name, c.help)).map(|c| Found {
            name: c.name.into(),
            help: c.help.into(),
            place: c.context.place(),
            key: self.key_of(c).into(),
            here: here.contains(&c.id),
            action: c.action.clone(),
        });
        // A module of every kind can be added from here too.
        let on_the_floor = self.view.tab == Tab::Modules && self.view.sample.is_none() && !self.view.mixer;
        let kinds = self.kinds_to_add().map(|kind| kind.descriptor).map(|d| Found {
            name: format!("Add module: {}", d.name.as_str()),
            help: String::new(),
            place: Context::Modules.place(),
            key: String::new(),
            here: on_the_floor,
            action: Action::AddModule { kind: d.id.as_str().into(), pos: [0.0, 0.0] },
        });
        // And the help page of every kind can be read. That of an older version of a module
        // is reached from a module of that version.
        let newest = self.kinds.iter().map(|kind| kind.descriptor).filter(|d| self.is_newest(d.id.as_str()));
        let pages = newest.map(|d| Found {
            name: format!("Help page: {}", d.name.as_str()),
            help: "What it is for, and what each of its settings does".into(),
            place: Context::Anywhere.place(),
            key: String::new(),
            here: true,
            action: Action::ShowHelpPage(Some(d.id.as_str().into())),
        });
        let others = kinds.chain(pages).filter(|found| wanted(&found.name, ""));
        let mut found: Vec<Found> = commands.chain(others).collect();
        found.sort_by_key(|found| !found.here);
        found
    }

    /// How many things the command search looks through.
    pub fn searchable(&self) -> usize {
        let pages = self.kinds.iter().filter(|kind| self.is_newest(kind.descriptor.id.as_str())).count();
        COMMANDS.len() + self.kinds_to_add().count() + pages
    }

    /// The help page that is open.
    pub fn help_page(&self) -> Option<HelpPage> {
        let kind =
            self.kinds.iter().find(|kind| Some(kind.descriptor.id.as_str()) == self.view.help_page.as_deref())?;
        let lines = kind.help.params.as_slice();
        let setting = |(i, param): (usize, &noot_module_api::Param)| HelpSetting {
            name: param.name.as_str().into(),
            range: match param.labels.as_slice() {
                [] => format!("{} to {}", show_value(param, param.min), show_value(param, param.max)),
                labels => labels.iter().map(|label| label.as_str()).collect::<Vec<_>>().join(", "),
            },
            does: lines.get(i).map_or(String::new(), |line| line.as_str().into()),
        };
        Some(HelpPage {
            name: kind.descriptor.name.as_str().into(),
            about: kind.help.about.as_str().into(),
            settings: kind.descriptor.params.as_slice().iter().enumerate().map(setting).collect(),
        })
    }

    /// Does what the command search found, and shuts the search. What does not work where
    /// the user is says where it does.
    pub fn run_found(&mut self, found: Found) {
        self.view.searching = false;
        if found.here {
            self.run(found.action);
        } else {
            self.status = format!("{} works in the {}", found.name, found.place.to_lowercase());
        }
    }
}
