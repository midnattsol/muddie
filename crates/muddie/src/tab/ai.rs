//! What an AI asks of a session through Muddie's MCP (crate::mcp): its
//! rules, its scripts and its plugins, read and changed as the player would
//! change them, checked the same way, and each change said.

use std::path::{Component, Path, PathBuf};

use super::*;

impl Tab {
    /// The scripts folder of the profile, which there must be.
    fn scripts_folder(&self) -> Result<PathBuf, String> {
        self.own_scripts_dir()
            .ok_or_else(|| "This session has no profile, so no scripts folder.".to_owned())
    }

    /// `path` inside the scripts folder, if it stays in it and is a script.
    fn script_path(&self, path: &str) -> Result<PathBuf, String> {
        let wanted = Path::new(path.trim());
        let inside = wanted
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
        let script = wanted.extension().is_some_and(|ending| ending == "luau");
        match (inside, script) {
            (true, true) => Ok(self.scripts_folder()?.join(wanted)),
            _ => Err(format!(
                "{path} is not a script inside the scripts folder: a path such as Folder/name.luau"
            )),
        }
    }

    /// The scripts of the profile, by their paths inside its folder.
    pub(crate) fn scripts_listed(&self) -> Result<String, String> {
        let folder = self.scripts_folder()?;
        let mut listed: Vec<String> = (self.own_scripts().into_iter())
            .filter_map(|(path, _)| {
                let inside = path.strip_prefix(&folder).ok()?;
                Some(inside.to_string_lossy().replace('\\', "/"))
            })
            .collect();
        listed.sort();
        Ok(match listed.is_empty() {
            true => "There are no scripts yet.".to_owned(),
            false => listed.join("\n"),
        })
    }

    pub(crate) fn script_text(&self, path: &str) -> Result<String, String> {
        std::fs::read_to_string(self.script_path(path)?).map_err(|error| error.to_string())
    }

    /// Writes a script, if its code compiles, and runs the scripts again.
    pub(crate) fn write_script(&mut self, path: &str, code: &str) -> Result<String, String> {
        let file = self.script_path(path)?;
        if let Some((line, error)) = self.scripts.check(code) {
            return Err(format!("Not written: line {line}: {error}"));
        }
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        }
        crate::whole::write(&file, code).map_err(|error| error.to_string())?;
        self.load_scripts();
        self.note(&trf("An AI wrote the script {0}.", &[path]));
        Ok(format!("{path} is written, and the scripts run again."))
    }

    /// The plugins there are, and which are on.
    pub(crate) fn plugins_listed(&self) -> String {
        let listed: Vec<String> = (self.plugins().iter())
            .map(|plugin| {
                let on = if self.plugin_on(plugin) { "on" } else { "off" };
                format!("{} ({on}): {}", plugin.shown_name(), plugin.about())
            })
            .collect();
        match listed.is_empty() {
            true => "There are no plugins.".to_owned(),
            false => listed.join("\n"),
        }
    }

    pub(crate) fn switch_plugin(&mut self, name: &str, on: bool) -> Result<String, String> {
        if self.plugin(name).is_none() {
            return Err(format!("There is no plugin {name}."));
        }
        self.enable_plugin(name, on);
        Ok(format!("{name} is {}.", if on { "on" } else { "off" }))
    }
}

/// The kind of rule an AI names, as rules.toml names it.
fn kind_of(name: &str) -> Result<crate::rules::Kind, String> {
    use crate::rules::Kind;
    match name.trim() {
        "trigger" => Ok(Kind::Trigger),
        "alias" => Ok(Kind::Alias),
        "macro" => Ok(Kind::Macro),
        "timer" => Ok(Kind::Timer),
        "gauge" => Ok(Kind::Gauge),
        other => Err(format!(
            "There is no kind of rule {other}: trigger, alias, macro, timer or gauge."
        )),
    }
}

/// Where `rule` goes among `list`: in place of the one of its folder and
/// name, or last. Whether it took one's place.
fn put_one<R: crate::rules::Ruled + Clone>(list: &mut Vec<R>, rule: &R) -> bool {
    let same =
        |known: &R| known.title() == rule.title() && known.folder().trim() == rule.folder().trim();
    match list.iter().position(same) {
        Some(at) => {
            list[at] = rule.clone();
            true
        }
        None => {
            list.push(rule.clone());
            false
        }
    }
}

/// What a rule's TOML calls it, to say which was changed.
fn rule_title(kind: &str, text: &str) -> String {
    let table: toml::Table = toml::from_str(text).unwrap_or_default();
    let field = |name: &str| {
        table
            .get(name)
            .and_then(|value| value.as_str())
            .map(str::to_owned)
    };
    (field("name").filter(|name| !name.is_empty()))
        .or_else(|| field("pattern"))
        .or_else(|| field("key"))
        .unwrap_or_else(|| kind.to_owned())
}

/// The one of `list` in `folder` called `name`, as its TOML.
fn one_of<R: crate::rules::Ruled + serde::Serialize>(
    list: &[R],
    name: &str,
    folder: &str,
) -> Option<Result<String, String>> {
    let found = (list.iter())
        .find(|known| known.title() == name && known.folder().trim() == folder.trim())?;
    Some(toml::to_string_pretty(found).map_err(|error| error.to_string()))
}

impl Tab {
    /// The rules of a kind, or of every kind: a line each, its kind, its
    /// folder and name, and whether it is on.
    pub(crate) fn rules_listed(&self, kind: Option<&str>) -> Result<String, String> {
        let kinds = match kind {
            Some(kind) => vec![kind_of(kind)?],
            None => ["trigger", "alias", "macro", "timer", "gauge"]
                .iter()
                .map(|kind| kind_of(kind))
                .collect::<Result<_, _>>()?,
        };
        let mut lines = Vec::new();
        for kind in kinds {
            let Some(list) = self.rules.list(kind) else {
                continue;
            };
            for index in 0..list.len() {
                let on = if list.enabled(index) { "" } else { " (off)" };
                let folder = list.folder(index).trim();
                let name = list.title(index);
                let kind = format!("{kind:?}").to_lowercase();
                lines.push(match folder.is_empty() {
                    true => format!("{kind}: {name}{on}"),
                    false => format!("{kind}: {folder} / {name}{on}"),
                });
            }
        }
        Ok(match lines.is_empty() {
            true => "There are no rules.".to_owned(),
            false => lines.join("\n"),
        })
    }

    /// One rule, as its TOML in rules.toml.
    pub(crate) fn rule_text(&self, kind: &str, name: &str, folder: &str) -> Result<String, String> {
        let rules = &self.rules;
        let found = match kind_of(kind)? {
            crate::rules::Kind::Trigger => one_of(&rules.triggers, name, folder),
            crate::rules::Kind::Alias => one_of(&rules.aliases, name, folder),
            crate::rules::Kind::Macro => one_of(&rules.macros, name, folder),
            crate::rules::Kind::Timer => one_of(&rules.timers, name, folder),
            _ => one_of(&rules.gauges, name, folder),
        };
        found.unwrap_or_else(|| Err(format!("There is no {kind} {name} there.")))
    }

    /// Puts one rule, as its TOML, in place of the one of its folder and
    /// name, or adds it: read first, saved, and run at once.
    pub(crate) fn put_rule(&mut self, kind: &str, text: &str) -> Result<String, String> {
        use crate::rules::Kind;
        let read = |error: toml::de::Error| format!("The {kind} cannot be read: {error}");
        let replaced = std::cell::Cell::new(false);
        match kind_of(kind)? {
            Kind::Trigger => {
                let rule = toml::from_str(text).map_err(read)?;
                self.change_rules(|rules| replaced.set(put_one(&mut rules.triggers, &rule)));
            }
            Kind::Alias => {
                let rule = toml::from_str(text).map_err(read)?;
                self.change_rules(|rules| replaced.set(put_one(&mut rules.aliases, &rule)));
            }
            Kind::Macro => {
                let rule = toml::from_str(text).map_err(read)?;
                self.change_rules(|rules| replaced.set(put_one(&mut rules.macros, &rule)));
            }
            Kind::Timer => {
                let rule = toml::from_str(text).map_err(read)?;
                self.change_rules(|rules| replaced.set(put_one(&mut rules.timers, &rule)));
            }
            _ => {
                let rule = toml::from_str(text).map_err(read)?;
                self.change_rules(|rules| replaced.set(put_one(&mut rules.gauges, &rule)));
            }
        }
        let what = format!("{kind} {}", rule_title(kind, text));
        self.note(&trf("An AI changed the rules: {0}.", &[&what]));
        Ok(match replaced.get() {
            true => format!("The {kind} was changed, and runs."),
            false => format!("The {kind} was added, and runs."),
        })
    }

    /// Takes away the rule of a kind in `folder` called `name`.
    pub(crate) fn remove_rule(
        &mut self,
        kind: &str,
        name: &str,
        folder: &str,
    ) -> Result<String, String> {
        let kind_now = kind_of(kind)?;
        let at = (self.rules.list(kind_now)).and_then(|list| {
            (0..list.len()).find(|&index| {
                list.title(index) == name && list.folder(index).trim() == folder.trim()
            })
        });
        let Some(at) = at else {
            return Err(format!("There is no {kind} {name} there."));
        };
        self.change_rules(|rules| {
            if let Some(list) = rules.list_mut(kind_now) {
                list.remove(at);
            }
        });
        let what = format!("{kind} {name}");
        self.note(&trf("An AI took away from the rules: {0}.", &[&what]));
        Ok(format!("The {kind} {name} is gone."))
    }

    /// What scripts keep, a line each: its name and its value as JSON.
    pub(crate) fn variables_listed(&self) -> String {
        let listed: Vec<String> = (self.scripts.variables().into_iter())
            .map(|(name, value)| format!("{name} = {value}"))
            .collect();
        match listed.is_empty() {
            true => "There are no variables.".to_owned(),
            false => listed.join("\n"),
        }
    }

    /// Sets a variable to a value, as JSON, or forgets it given null.
    pub(crate) fn put_variable(
        &mut self,
        name: &str,
        value: serde_json::Value,
    ) -> Result<String, String> {
        let gone = value.is_null();
        self.scripts.set_variable(name, (!gone).then_some(value))?;
        self.run_actions();
        self.note(&trf("An AI changed the variable {0}.", &[name]));
        Ok(match gone {
            true => format!("{name} is forgotten."),
            false => format!("{name} is set."),
        })
    }

    /// Runs Luau as the palette's Run Lua does: what it prints is what it
    /// answers, and its errors.
    pub(crate) fn try_luau(&mut self, code: &str) -> Result<String, String> {
        self.palette.answer.clear();
        self.palette.answering = true;
        self.palette.answer_failed = false;
        self.scripts.exec("ai", code);
        self.run_actions();
        self.palette.answering = false;
        self.note(tr("An AI ran Luau."));
        let failed = std::mem::take(&mut self.palette.answer_failed);
        let said: Vec<String> = (std::mem::take(&mut self.palette.answer).into_iter())
            .map(|said| said.text)
            .collect();
        let said = match said.is_empty() {
            true => "Run, and it printed nothing.".to_owned(),
            false => said.join("\n"),
        };
        match failed {
            true => Err(said),
            false => Ok(said),
        }
    }

    /// The sound files there are for the profile, by the names scripts
    /// play them by.
    pub(crate) fn sounds_listed(&self) -> String {
        let Some(profiles) = &self.profiles else {
            return "There is no configuration folder.".to_owned();
        };
        let mut listed = Vec::new();
        for folder in profiles.sound_dirs(self.profile.as_deref()) {
            let mut found = Vec::new();
            crate::profile::walk(&folder, &mut |path| {
                if let (true, Ok(inside)) = (path.is_file(), path.strip_prefix(&folder)) {
                    found.push(inside.to_string_lossy().replace('\\', "/"));
                }
            });
            found.sort();
            listed.extend(found);
        }
        match listed.is_empty() {
            true => "There are no sounds in the sounds folders.".to_owned(),
            false => listed.join("\n"),
        }
    }
}

impl Tab {
    /// A profile was changed from outside, as by an AI: a session playing
    /// with it and not connected takes it now; one connected, on
    /// reconnecting, as the Profiles window's changes are taken.
    pub(crate) fn profile_changed_outside(&mut self, name: &str) {
        if self.uses_profile(name) && !self.is_connected() {
            self.select_profile(Some(name.to_owned()));
        }
    }
}
