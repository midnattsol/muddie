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
const NOT_SETTINGS: [(&str, &str); 8] = [
    (
        "ai_only_looks",
        "Only the player chooses whether an AI may only look.",
    ),
    (
        "ai_writes_plugins",
        "Only the player chooses whether an AI may write plugins.",
    ),
    (
        "shortcuts",
        "The keys of shortcuts are set with shortcut_set.",
    ),
    (
        "ai_setup",
        "Only the player lets an AI set Muddie up, or not.",
    ),
    (
        "font_file",
        "Only the player chooses a font file from their computer.",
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
        match (self.settings.ai.ai_setup, self.ai.is_some()) {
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
            // Who asked has stopped waiting, and may ask again: not done.
            if std::time::Instant::now() > one.until {
                continue;
            }
            let from = one.arguments["from"].as_u64();
            // Lists, and the reference, a page at a time.
            let answer =
                (self.do_asked(&one.tool, &one.arguments)).map(|said| match one.tool.as_str() {
                    list if list.ends_with("_list") => {
                        crate::mcp::page(&said, from, crate::mcp::PAGE)
                    }
                    "reference_get" => crate::mcp::page(&said, from, 800),
                    _ => said,
                });
            if let Some(profiles) = &self.profiles {
                log_asked(profiles.folder(), &one.tool, &answer);
            }
            let _ = one.answer.send(answer);
        }
    }

    pub(super) fn start_ai(&mut self) {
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
    pub(super) fn do_asked(&mut self, tool: &str, arguments: &Value) -> Result<String, String> {
        crate::mcp::check(tool, arguments)?;
        let reads = tool.ends_with("_list") || tool.ends_with("_get");
        if self.settings.ai.ai_only_looks && !reads {
            return Err("Muddie lets the AI only look, not change anything: the player chooses that in Settings, AI.".to_owned());
        }
        let plugin = (arguments["path"].as_str()).is_some_and(|path| {
            let trimmed = path.trim();
            trimmed
                .get(..8)
                .is_some_and(|head| head.eq_ignore_ascii_case("plugins/"))
        });
        let writes = ["script_set", "script_remove"].contains(&tool);
        if writes && plugin && !self.settings.ai.ai_writes_plugins {
            return Err("Muddie does not let the AI write plugins: the player chooses that in Settings, AI. Scripts can be written outside plugins/.".to_owned());
        }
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
                // As checked: an array of texts, [] for none.
                let keys: Vec<String> = (arguments["keys"].as_array().into_iter().flatten())
                    .filter_map(|key| key.as_str().map(str::to_owned))
                    .collect();
                self.change_shortcut(&text("name")?, &keys)
            }
            "profiles_list" => self.profiles_listed(),
            "profile_get" => self.profile_shown(&text("name")?),
            "profile_set" => self.change_profile(&text("name")?, &text("changes")?),
            "plugin_setting_set" => {
                let (plugin, setting) = (text("name")?, text("setting")?);
                let at = self.session_asked(arguments)?;
                self.set_plugin_setting(at, &plugin, &setting, arguments["value"].clone())
            }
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
        let at = self.session_asked(arguments)?;
        let tab = &mut self.tabs[at];
        // Each answer says whose session it is of: the one on screen may
        // not be the one the AI thinks.
        let whose = match tab.profile_name() {
            Some(profile) => format!("Session of the profile {profile}:\n"),
            None => "Session with no profile:\n".to_owned(),
        };
        // But what is read to be written back, as it is.
        let done = Self::session_tool(tab, tool, arguments, folder);
        match ["script_get", "rule_get"].contains(&tool) {
            true => done,
            false => done.map(|said| whose + &said),
        }
    }

    /// The session a tool is asked of: that of the profile it names, the
    /// one on screen first, or else the one on screen.
    fn session_asked(&self, arguments: &Value) -> Result<usize, String> {
        let Some(profile) = arguments["profile"].as_str() else {
            return Ok(self.active);
        };
        let of = |tab: &crate::tab::Tab| tab.profile_name() == Some(profile);
        match of(&self.tabs[self.active]) {
            true => Ok(self.active),
            false => (self.tabs.iter().position(of))
                .ok_or_else(|| format!("No session of the profile {profile} is open.")),
        }
    }

    /// What one tool of the session on screen does.
    fn session_tool(
        tab: &mut crate::tab::Tab,
        tool: &str,
        arguments: &Value,
        folder: &str,
    ) -> Result<String, String> {
        let text = |name: &str| -> Result<String, String> {
            (arguments[name].as_str())
                .map(str::to_owned)
                .ok_or_else(|| format!("{tool} needs {name}"))
        };
        match tool {
            "rules_list" => tab.rules_listed(arguments["kind"].as_str()),
            "rule_get" => tab.rule_text(&text("kind")?, &text("name")?, folder),
            "rule_set" => tab.put_rule(&text("kind")?, &text("rule")?),
            "rule_remove" => tab.remove_rule(&text("kind")?, &text("name")?, folder),
            "scripts_list" => tab.scripts_listed(),
            "script_get" => tab.script_text(&text("path")?),
            "script_set" => tab.write_script(&text("path")?, &text("code")?),
            "script_remove" => tab.remove_script(&text("path")?),
            "output_get" => {
                let lines = arguments["lines"].as_u64().unwrap_or(100).clamp(1, 1000);
                Ok(cap_output(tab.output_lines(lines as usize)))
            }
            "variables_list" => Ok(tab.variables_listed()),
            "variable_set" => tab.put_variable(&text("name")?, arguments["value"].clone()),
            "plugins_list" => Ok(tab.plugins_listed()),
            "plugin_get" => tab.plugin_text(&text("name")?),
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
        let mut whole =
            toml::Table::try_from(&self.settings.prefs).map_err(|error| error.to_string())?;
        whole.remove("font_file");
        toml::to_string_pretty(&whole).map_err(|error| error.to_string())
    }

    /// Changes the settings named in `changes`, a TOML of them: only keys
    /// there are, and all read as the settings file is, or none changed.
    fn change_settings(&mut self, changes: &str) -> Result<String, String> {
        let changes: toml::Table = toml::from_str(changes).map_err(|error| error.to_string())?;
        if changes.is_empty() {
            return Err("No settings to change.".to_owned());
        }
        check_finite(&toml::Value::Table(changes.clone()), "")?;
        if let Some((_, why)) = NOT_SETTINGS
            .iter()
            .find(|(not, _)| changes.contains_key(*not))
        {
            return Err((*why).to_owned());
        }
        let mut whole =
            toml::Table::try_from(&self.settings.prefs).map_err(|error| error.to_string())?;
        merged(&mut whole, changes.clone(), "")?;
        let prefs: crate::settings::Preferences = whole
            .try_into()
            .map_err(|error: toml::de::Error| error.to_string())?;
        self.settings.prefs = prefs;
        let ctx = self.ctx.clone();
        self.apply_settings(&ctx);
        let names: Vec<&str> = changes.keys().map(String::as_str).collect();
        let said = trf("An AI changed the settings: {0}.", &[&names.join(", ")]);
        self.tabs[self.active].say_again(&said, false);
        Ok(format!("Changed: {}.", names.join(", ")))
    }

    /// Gives the shortcut `name` the keys `keys`, each one it may have.
    fn change_shortcut(&mut self, name: &str, keys: &[String]) -> Result<String, String> {
        let presses: Vec<crate::shortcuts::Press> = (keys.iter())
            .map(|key| {
                crate::shortcuts::Press::parse(key)
                    .ok_or_else(|| format!("{key} is not a key Muddie knows."))
            })
            .collect::<Result<_, _>>()?;
        self.choose_keys(name, &presses)?;
        let kept: Vec<String> = presses
            .iter()
            .map(crate::shortcuts::Press::stored)
            .collect();
        let said = trf("An AI changed the keys of {0}.", &[name]);
        self.tabs[self.active].say_again(&said, false);
        Ok(match kept.is_empty() {
            true => format!("{name} has no keys now."),
            false => format!("{name}: {}.", kept.join(", ")),
        })
    }
}

/// Writes down what an AI asked, a line each, in `ai.log` beside the
/// settings: when, which tool, and whether it was done or why not; never
/// what it was given, which may be code or a value. Kept to a megabyte,
/// the one before beside it.
fn log_asked(folder: &std::path::Path, tool: &str, answer: &Result<String, String>) {
    use std::io::Write;
    let log = folder.join("ai.log");
    if std::fs::metadata(&log).is_ok_and(|meta| meta.len() > 1 << 20) {
        let _ = std::fs::rename(&log, folder.join("ai.log.1"));
    }
    let when = jiff::ZonedDateTime::now().strftime("%Y-%m-%d %H:%M:%S");
    let came = match answer {
        Ok(_) => "done".to_owned(),
        Err(why) => format!("refused: {}", why.lines().next().unwrap_or_default()),
    };
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log);
    if let Ok(mut file) = file {
        let _ = writeln!(file, "{when}\t{tool}\t{came}");
    }
}

/// Whether a profile is one the window would save: somewhere to connect,
/// a port there is and an encoding it can read.
fn sound_profile(profile: &crate::profile::Profile) -> Result<(), String> {
    if profile.host.trim().is_empty() {
        return Err("A profile needs a server: host.".to_owned());
    }
    if profile.port == 0 {
        return Err("A profile needs a port from 1 to 65535.".to_owned());
    }
    if muddie_core::decode::Decoder::for_label(&profile.encoding).is_none() {
        return Err(format!(
            "{} is not an encoding Muddie knows: auto suits most servers.",
            profile.encoding
        ));
    }
    Ok(())
}

/// Every shortcut, a line each: its name, where it works, what it does and
/// the keys it is pressed with now; and, where they are others, those the
/// player chose under a script's, and its own, to put back.
fn shortcuts_listed() -> String {
    let written = |keys: &[crate::shortcuts::Press]| match keys.is_empty() {
        true => "no keys".to_owned(),
        false => keys
            .iter()
            .map(crate::shortcuts::Press::stored)
            .collect::<Vec<_>>()
            .join(", "),
    };
    (crate::shortcuts::ALL.iter())
        .map(|shortcut| {
            let (now, chosen, own) = (shortcut.keys(), shortcut.chosen_keys(), shortcut.defaults());
            let mut line = format!(
                "{} ({}): {} — {}",
                shortcut.id,
                shortcut.place.id(),
                shortcut.about(),
                written(&now)
            );
            if now != chosen {
                line += &format!(" (a script's; chosen: {})", written(&chosen));
            }
            if chosen != own {
                line += &format!(" (its own: {})", written(own));
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Rejects non-finite TOML floats (`NaN`, `inf`, `-inf`).
fn check_finite(value: &toml::Value, inside: &str) -> Result<(), String> {
    match value {
        toml::Value::Float(number) if !number.is_finite() => {
            Err(format!("{inside} must be a finite number."))
        }
        toml::Value::Table(table) => {
            for (key, item) in table {
                let named = if inside.is_empty() {
                    key.clone()
                } else {
                    format!("{inside}.{key}")
                };
                check_finite(item, &named)?;
            }
            Ok(())
        }
        toml::Value::Array(items) => {
            for item in items {
                check_finite(item, inside)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Caps `output_get` text to at most [`crate::mcp::MOST_BYTES`], keeping the
/// most recent lines.
fn cap_output(text: String) -> String {
    let limit = crate::mcp::MOST_BYTES;
    if text.len() <= limit {
        return text;
    }
    let mut kept = Vec::new();
    let mut bytes = 0usize;
    for line in text.lines().rev() {
        let extra = if kept.is_empty() {
            line.len()
        } else {
            line.len() + 1
        };
        if !kept.is_empty() && bytes + extra > limit {
            break;
        }
        if kept.is_empty() && line.len() > limit {
            let mut start = line.len() - limit;
            while !line.is_char_boundary(start) {
                start += 1;
            }
            kept.push(&line[start..]);
            break;
        }
        bytes += extra;
        kept.push(line);
    }
    kept.reverse();
    kept.join("\n")
}

/// `changes` put over `whole`, key by key and inside tables, as a
/// profile's session: only keys there are, or what is not.
fn merged(whole: &mut toml::Table, changes: toml::Table, inside: &str) -> Result<(), String> {
    for (key, value) in changes {
        let named = format!("{inside}{key}");
        match (whole.get_mut(&key), value) {
            (None, _) => return Err(format!("There is no {named}.")),
            (Some(toml::Value::Table(there)), toml::Value::Table(more)) => {
                merged(there, more, &format!("{named}."))?;
            }
            (Some(there), value) => *there = value,
        }
    }
    Ok(())
}

impl App {
    fn profiles_listed(&self) -> Result<String, String> {
        let profiles = self
            .profiles
            .as_ref()
            .ok_or("There is no configuration folder.")?;
        let listed: Vec<String> = (profiles.names().into_iter())
            .map(|name| match profiles.load(&name) {
                Ok(profile) => {
                    let address = crate::profile::address_with_port(&profile.host, profile.port);
                    format!("{name}: {address}")
                }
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
        let existing = profiles
            .names()
            .into_iter()
            .find(|known| known.eq_ignore_ascii_case(name));
        let made = existing.is_none();
        let target = existing.as_deref().unwrap_or(name);
        let profile = match made {
            true => crate::profile::Profile::default(),
            false => profiles.load(target)?,
        };
        let mut whole = toml::Table::try_from(&profile).map_err(|error| error.to_string())?;
        if NOT_OF_PROFILES.iter().any(|not| changes.contains_key(*not)) {
            return Err("A profile's plugins are switched with plugin_set.".to_owned());
        }
        // Trusting a server whose certificate says it is another is the
        // player's to choose, as letting an AI in is.
        // Where a profile connects is the player's to change: else its
        // password could be sent elsewhere. A new one has none yet.
        if let Some(key) = (!made)
            .then(|| {
                ["host", "port", "tls"]
                    .into_iter()
                    .find(|key| changes.contains_key(*key))
            })
            .flatten()
        {
            return Err(format!(
                "Where the profile {name} connects, its {key}, is for the player to change, in the profile: its password goes there."
            ));
        }
        if changes.contains_key("verify_certificate") {
            return Err("Whether to check the server's certificate is for the player to choose, in the profile.".to_owned());
        }
        merged(&mut whole, changes, "")?;
        let profile: crate::profile::Profile = whole
            .try_into()
            .map_err(|error: toml::de::Error| error.to_string())?;
        sound_profile(&profile)?;
        profiles.save(target, &profile)?;
        self.hand_profile(target, &profile);
        let said = match made {
            true => trf("An AI made the profile {0}.", &[target]),
            false => trf("An AI changed the profile {0}.", &[target]),
        };
        self.tabs[self.active].say_again(&said, false);
        Ok(match made {
            true => format!("The profile {target} is made."),
            false => format!("The profile {target} is changed."),
        })
    }
}

impl App {
    /// Changes what a plugin lets choose, as the player would in its tab:
    /// in every session of the profile on screen, checked, and said.
    fn set_plugin_setting(
        &mut self,
        at: usize,
        plugin: &str,
        setting: &str,
        value: Value,
    ) -> Result<String, String> {
        let tab = &self.tabs[at];
        let group = (tab.plugin(plugin).map(|found| found.folder().to_owned()))
            .ok_or_else(|| format!("There is no plugin {plugin}."))?;
        let profile = (tab.profile_name().map(str::to_owned))
            .ok_or("The session on screen has no profile.")?;
        self.change_plugin_setting(&profile, &group, setting, value.clone())?;
        let said = trf("An AI changed {0} of {1}.", &[setting, plugin]);
        self.tabs[self.active].say_again(&said, false);
        Ok(format!(
            "Session of the profile {profile}:\n{setting} of {plugin} is now {value}."
        ))
    }
}

#[cfg(test)]
mod validation_tests {
    use super::*;

    #[test]
    fn settings_validation_rejects_nan_inf_and_font_file() {
        assert!(NOT_SETTINGS.iter().any(|(key, _)| *key == "font_file"));

        let nan_table: toml::Table = toml::from_str("ui_scale = nan\n").unwrap();
        assert!(check_finite(&toml::Value::Table(nan_table), "").is_err());

        let inf_table: toml::Table = toml::from_str("font_size = inf\n").unwrap();
        assert!(check_finite(&toml::Value::Table(inf_table), "").is_err());

        let neg_inf: toml::Table = toml::from_str("line_spacing = -inf\n").unwrap();
        assert!(check_finite(&toml::Value::Table(neg_inf), "").is_err());

        let ok_table: toml::Table = toml::from_str("ui_scale = 1.25\n").unwrap();
        assert!(check_finite(&toml::Value::Table(ok_table), "").is_ok());
    }

    #[test]
    fn output_get_is_capped_to_most_bytes_keeping_recent_lines() {
        let line = "a".repeat(1000);
        let big = (0..100)
            .map(|i| format!("{i:03}:{line}"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(big.len() > crate::mcp::MOST_BYTES);
        let capped = cap_output(big);
        assert!(capped.len() <= crate::mcp::MOST_BYTES);
        assert!(capped.ends_with(&format!("099:{line}")));
        assert!(!capped.contains("000:"));
    }
}
