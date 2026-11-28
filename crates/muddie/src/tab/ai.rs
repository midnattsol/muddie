//! What an AI asks of a session through Muddie's MCP (crate::mcp): its
//! rules, its scripts and its plugins, read and changed as the player would
//! change them, checked the same way, and each change said.

use std::path::{Component, Path, PathBuf};

use super::*;

impl Tab {
    /// The rules, as their file has them.
    pub(crate) fn rules_toml(&self) -> Result<String, String> {
        toml::to_string_pretty(&self.rules).map_err(|error| error.to_string())
    }

    /// Puts `text`, a whole rules.toml, in place of the rules: read first,
    /// and nothing changed if it cannot be; saved, and run at once.
    pub(crate) fn put_rules(&mut self, text: &str) -> Result<String, String> {
        let rules: Rules = toml::from_str(text).map_err(|error| error.to_string())?;
        self.change_rules(|now| *now = rules.clone());
        self.note(tr("An AI changed the rules."));
        Ok("The rules are in place and running.".to_owned())
    }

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
