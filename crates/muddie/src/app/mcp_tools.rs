//! The open Muddie doing what an AI asks through `muddie --mcp`: listening
//! while its settings say so, and doing, between frames, what is asked, on
//! the session on screen, as the player would and checked the same way.
//! Each change is said. The tools are listed in crate::mcp, one way to do
//! each thing.

use serde_json::Value;

use super::*;
use crate::mcp::listen::{Asked, Listening};

/// Settings an AI neither sees nor sets: the keys of shortcuts, which have
/// tools of their own; whether an AI may set Muddie up, which the player
/// alone decides; and how the window was left.
const NOT_SETTINGS: [(&str, &str); 5] = [
    (
        "shortcuts",
        "The keys of shortcuts are set with shortcut_set.",
    ),
    (
        "ai_setup",
        "Only the player lets an AI set Muddie up, or not.",
    ),
    (
        "open_folders",
        "That is how the window was left, not a setting.",
    ),
    (
        "automation_panes",
        "That is how the window was left, not a setting.",
    ),
    (
        "code_heights",
        "That is how the window was left, not a setting.",
    ),
];

/// Keys of a profile an AI does not set: its plugins, which have a tool of
/// their own.
const NOT_OF_PROFILES: [&str; 4] = [
    "plugins_on",
    "plugins_off",
    "plugins_declined",
    "plugins_installed",
];

impl App {
    /// Listens while the settings say so, and does what was asked since.
    pub(super) fn serve_ai(&mut self) {
        match (self.settings.ai_setup, self.ai.is_some()) {
            (true, false) if !self.ai_failed => self.start_ai(),
            (false, _) => {
                self.ai = None;
                self.ai_failed = false;
            }
            _ => {}
        }
        let asked: Vec<Asked> = (self.ai.as_ref())
            .map(|listening| listening.asked.try_iter().collect())
            .unwrap_or_default();
        for one in asked {
            let answer = self.do_asked(&one.tool, &one.arguments);
            let _ = one.answer.send(answer);
        }
    }

    fn start_ai(&mut self) {
        let Some(profiles) = &self.profiles else {
            return;
        };
        let door = crate::mcp::door(profiles.folder());
        let ctx = self.ctx.clone();
        match Listening::start(door, move || ctx.request_repaint()) {
            Ok(listening) => self.ai = Some(listening),
            Err(error) => {
                self.ai_failed = true;
                let said = trf("An AI cannot set up Muddie: {0}", &[&error]);
                self.tabs[self.active].say_again(&said, true);
            }
        }
    }

    /// Does one thing asked: what came of it, or why not.
    fn do_asked(&mut self, tool: &str, arguments: &Value) -> Result<String, String> {
        let text = |name: &str| -> Result<String, String> {
            (arguments[name].as_str())
                .map(str::to_owned)
                .ok_or_else(|| format!("{tool} needs {name}"))
        };
        let folder = arguments["folder"].as_str().unwrap_or_default();
        match tool {
            "reference_get" => (crate::mcp::reference(&text("part")?).map(str::to_owned))
                .ok_or_else(|| "The parts are scripting, types and plugins.".to_owned()),
            "settings_get" => self.settings_shown(),
            "settings_set" => self.change_settings(&text("changes")?),
            "shortcuts_list" => Ok(shortcuts_listed()),
            "shortcut_set" => {
                let keys: Vec<String> = (arguments["keys"].as_array().into_iter().flatten())
                    .filter_map(|key| key.as_str().map(str::to_owned))
                    .collect();
                self.change_shortcut(&text("name")?, &keys)
            }
            "profiles_list" => self.profiles_listed(),
            "profile_get" => self.profile_shown(&text("name")?),
            "profile_set" => self.change_profile(&text("name")?, &text("changes")?),
            _ => self.do_in_session(tool, arguments, folder),
        }
    }

    /// What is asked of the session on screen.
    fn do_in_session(
        &mut self,
        tool: &str,
        arguments: &Value,
        folder: &str,
    ) -> Result<String, String> {
        let text = |name: &str| -> Result<String, String> {
            (arguments[name].as_str())
                .map(str::to_owned)
                .ok_or_else(|| format!("{tool} needs {name}"))
        };
        let tab = &mut self.tabs[self.active];
        match tool {
            "rules_list" => tab.rules_listed(arguments["kind"].as_str()),
            "rule_get" => tab.rule_text(&text("kind")?, &text("name")?, folder),
            "rule_set" => tab.put_rule(&text("kind")?, &text("rule")?),
            "rule_remove" => tab.remove_rule(&text("kind")?, &text("name")?, folder),
            "scripts_list" => tab.scripts_listed(),
            "script_get" => tab.script_text(&text("path")?),
            "script_set" => tab.write_script(&text("path")?, &text("code")?),
            "variables_list" => Ok(tab.variables_listed()),
            "variable_set" => tab.put_variable(&text("name")?, arguments["value"].clone()),
            "plugins_list" => Ok(tab.plugins_listed()),
            "plugin_set" => {
                let on = arguments["on"].as_bool().ok_or("plugin_set needs on")?;
                tab.switch_plugin(&text("name")?, on)
            }
            "sounds_list" => Ok(tab.sounds_listed()),
            "luau_run" => tab.try_luau(&text("code")?),
            other => Err(format!("There is no tool {other}.")),
        }
    }

    /// The settings an AI sees, as their file has them.
    fn settings_shown(&self) -> Result<String, String> {
        let mut whole = toml::Table::try_from(&self.settings).map_err(|error| error.to_string())?;
        for (key, _) in NOT_SETTINGS {
            whole.remove(key);
        }
        toml::to_string_pretty(&whole).map_err(|error| error.to_string())
    }

    /// Changes the settings named in `changes`, a TOML of them: only keys
    /// there are, and all read as the settings file is, or none changed.
    fn change_settings(&mut self, changes: &str) -> Result<String, String> {
        let changes: toml::Table = toml::from_str(changes).map_err(|error| error.to_string())?;
        let mut whole = toml::Table::try_from(&self.settings).map_err(|error| error.to_string())?;
        for (key, value) in &changes {
            if let Some((_, why)) = NOT_SETTINGS.iter().find(|(not, _)| not == key) {
                return Err((*why).to_owned());
            }
            if !whole.contains_key(key) {
                return Err(format!("There is no setting {key}."));
            }
            whole.insert(key.clone(), value.clone());
        }
        let settings: Settings = whole
            .try_into()
            .map_err(|error: toml::de::Error| error.to_string())?;
        self.settings = settings;
        let ctx = self.ctx.clone();
        self.apply_settings(&ctx);
        let names: Vec<&str> = changes.keys().map(String::as_str).collect();
        let said = trf("An AI changed the settings: {0}.", &[&names.join(", ")]);
        self.tabs[self.active].say_again(&said, false);
        Ok(format!("Changed: {}.", names.join(", ")))
    }

    /// Gives the shortcut `name` the keys `keys`, each one it may have.
    fn change_shortcut(&mut self, name: &str, keys: &[String]) -> Result<String, String> {
        let kept: Vec<String> = (keys.iter())
            .map(|key| {
                crate::shortcuts::check_for_scripts(name, key)
                    .map_err(|why| format!("{name}: {key} {why}"))
            })
            .collect::<Result<_, _>>()?;
        (self.settings.shortcuts).insert(name.to_owned(), kept.join(", "));
        let ctx = self.ctx.clone();
        self.apply_settings(&ctx);
        let said = trf("An AI changed the keys of {0}.", &[name]);
        self.tabs[self.active].say_again(&said, false);
        Ok(match kept.is_empty() {
            true => format!("{name} has no keys now."),
            false => format!("{name}: {}.", kept.join(", ")),
        })
    }
}

/// Every shortcut, a line each: its name, where it works, what it does and
/// its keys.
fn shortcuts_listed() -> String {
    (crate::shortcuts::for_scripts().into_iter())
        .map(|shortcut| {
            let keys = match shortcut.keys.is_empty() {
                true => "no keys".to_owned(),
                false => shortcut.keys.join(", "),
            };
            format!(
                "{} ({}): {} — {keys}",
                shortcut.name, shortcut.place, shortcut.about
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `changes` put over `whole`, a table inside one, as a profile's session,
/// key by key.
fn merged(whole: &mut toml::Table, changes: toml::Table) {
    for (key, value) in changes {
        match (whole.get_mut(&key), value) {
            (Some(toml::Value::Table(inside)), toml::Value::Table(more)) => merged(inside, more),
            (_, value) => {
                whole.insert(key, value);
            }
        }
    }
}

impl App {
    fn profiles_listed(&self) -> Result<String, String> {
        let profiles = self
            .profiles
            .as_ref()
            .ok_or("There is no configuration folder.")?;
        let listed: Vec<String> = (profiles.names().into_iter())
            .map(|name| match profiles.load(&name) {
                Ok(profile) => format!("{name}: {}:{}", profile.host, profile.port),
                Err(_) => format!("{name}: cannot be read"),
            })
            .collect();
        Ok(match listed.is_empty() {
            true => "There are no profiles.".to_owned(),
            false => listed.join("\n"),
        })
    }

    /// A profile as an AI sees it: all but its plugins.
    fn profile_shown(&self, name: &str) -> Result<String, String> {
        let profiles = self
            .profiles
            .as_ref()
            .ok_or("There is no configuration folder.")?;
        let profile = profiles.load(name)?;
        let mut whole = toml::Table::try_from(&profile).map_err(|error| error.to_string())?;
        for key in NOT_OF_PROFILES {
            whole.remove(key);
        }
        toml::to_string_pretty(&whole).map_err(|error| error.to_string())
    }

    /// Changes a profile, or makes it: only keys it has, read as its file
    /// is, or nothing changed.
    fn change_profile(&mut self, name: &str, changes: &str) -> Result<String, String> {
        let profiles = self
            .profiles
            .clone()
            .ok_or("There is no configuration folder.")?;
        let changes: toml::Table = toml::from_str(changes).map_err(|error| error.to_string())?;
        let made = !profiles.names().iter().any(|known| known == name);
        let profile = match made {
            true => crate::profile::Profile::default(),
            false => profiles.load(name)?,
        };
        let mut whole = toml::Table::try_from(&profile).map_err(|error| error.to_string())?;
        let session = toml::Table::try_from(crate::profile::SessionPrefs::default())
            .map_err(|error| error.to_string())?;
        whole
            .entry("session")
            .or_insert(toml::Value::Table(session));
        for key in changes.keys() {
            if NOT_OF_PROFILES.contains(&key.as_str()) {
                return Err("A profile's plugins are switched with plugin_set.".to_owned());
            }
            if !whole.contains_key(key) {
                return Err(format!("A profile has no {key}."));
            }
        }
        merged(&mut whole, changes);
        let profile: crate::profile::Profile = whole
            .try_into()
            .map_err(|error: toml::de::Error| error.to_string())?;
        profiles.save(name, &profile)?;
        for tab in &mut self.tabs {
            tab.profile_changed_outside(name);
        }
        // The Profiles window shows it as it is now, if it was showing it.
        if self.editing.as_ref().is_some_and(|edit| edit.name == name) {
            self.editing = None;
            if self.show_profiles {
                self.edit_profile(name);
            }
        }
        let said = match made {
            true => trf("An AI made the profile {0}.", &[name]),
            false => trf("An AI changed the profile {0}.", &[name]),
        };
        self.tabs[self.active].say_again(&said, false);
        Ok(match made {
            true => format!("The profile {name} is made."),
            false => format!("The profile {name} is changed."),
        })
    }
}
