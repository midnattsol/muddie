//! The open Muddie doing what an AI asks through `muddie --mcp`: listening
//! while its settings say so, and doing, between frames, what is asked, on
//! the session on screen, as the player would and checked the same way.
//! Each change is said.

use serde_json::Value;

use super::*;
use crate::mcp::listen::{Asked, Listening};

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
        let tab = &mut self.tabs[self.active];
        match tool {
            "settings_get" => toml::to_string_pretty(&self.settings).map_err(|e| e.to_string()),
            "settings_set" => self.change_settings(&text("changes")?),
            "shortcuts_get" => Ok(shortcuts_listed()),
            "shortcut_set" => {
                let keys: Vec<String> = (arguments["keys"].as_array().into_iter().flatten())
                    .filter_map(|key| key.as_str().map(str::to_owned))
                    .collect();
                self.change_shortcut(&text("name")?, &keys)
            }
            "rules_get" => tab.rules_toml(),
            "rules_set" => tab.put_rules(&text("rules")?),
            "scripts_list" => tab.scripts_listed(),
            "script_read" => tab.script_text(&text("path")?),
            "script_write" => tab.write_script(&text("path")?, &text("code")?),
            "plugins_list" => Ok(tab.plugins_listed()),
            "plugin_switch" => {
                let on = arguments["on"].as_bool().ok_or("plugin_switch needs on")?;
                tab.switch_plugin(&text("name")?, on)
            }
            other => Err(format!("There is no tool {other}.")),
        }
    }

    /// Changes the settings named in `changes`, a TOML of them: only keys
    /// there are, and all read as the settings file is, or none changed.
    fn change_settings(&mut self, changes: &str) -> Result<String, String> {
        let changes: toml::Table = toml::from_str(changes).map_err(|error| error.to_string())?;
        let mut whole = toml::Table::try_from(&self.settings).map_err(|error| error.to_string())?;
        for (key, value) in &changes {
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
