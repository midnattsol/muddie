//! The plugins made in this Muddie, which an AI writes through `script_set`
//! if the player lets it, under `plugins/`: their files checked as an
//! official plugin's are before it is kept, and never one in the place of
//! a plugin installed, which it would run as.

use std::path::PathBuf;

use super::*;
use crate::plugins::{Origin, Verdict};

/// What paths of the plugins made here start with, among the scripts.
pub(super) const OWN: &str = "plugins/";

impl Tab {
    /// The plugin's folder and the file `path` is, `plugins/Name/file`: its
    /// `plugin.toml`, its `rules.toml`, a script, or a module in `lib`.
    /// None of the way is a link: one would lead out of the folder.
    fn own_plugin_path(&self, path: &str) -> Result<(String, PathBuf), String> {
        let wrong = || {
            format!(
                "{path} is not a file of a plugin: plugins/Name/plugin.toml, plugins/Name/rules.toml, plugins/Name/name.luau or plugins/Name/lib/name.luau"
            )
        };
        let inside = path.trim().strip_prefix(OWN).ok_or_else(wrong)?;
        let (folder, file) = inside.split_once('/').ok_or_else(wrong)?;
        let script = crate::whole::inside(file, &["luau"])
            && file.strip_prefix("lib/").unwrap_or(file).split('/').count() == 1;
        let fits = matches!(file, "plugin.toml" | "rules.toml") || script;
        if !fits || !crate::plugins::valid_folder(folder) || crate::whole::reserved(folder) {
            return Err(wrong());
        }
        let profiles = (self.profiles.as_ref())
            .ok_or("This session has no profile, so no plugins of its own.")?;
        let mut at = profiles.own_plugins_dir();
        for part in std::path::Path::new(folder).join(file).components() {
            at.push(part);
            if std::fs::symlink_metadata(&at).is_ok_and(|there| there.file_type().is_symlink()) {
                return Err(format!("{path} goes through a link."));
            }
        }
        Ok((folder.to_owned(), at))
    }

    /// Whether `name` is a plugin's that was not made here.
    fn installed_named(&self, name: &str) -> bool {
        (self.plugins.iter()).any(|plugin| plugin.origin != Origin::Own && plugin.is_named(name))
    }

    /// Writes a file of a plugin made here, if it is fit, and runs the
    /// scripts again. Whether an AI may is the window's to say.
    pub(super) fn write_own_plugin(&mut self, path: &str, code: &str) -> Result<String, String> {
        let (folder, file) = self.own_plugin_path(path)?;
        let taken = |name: &str| {
            format!("{name} is the name of a plugin installed: one made here takes another.")
        };
        if self.installed_named(&folder) {
            return Err(taken(&folder));
        }
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        if name.ends_with(".luau") {
            if let Some((line, error)) = self.scripts.check(code) {
                return Err(format!("Not written: line {line}: {error}"));
            }
        } else if name == "rules.toml" {
            toml::from_str::<crate::rules::Rules>(code)
                .map_err(|error| format!("Not written: rules.toml: {}", error.message()))?;
        } else {
            // Checked as an official plugin's are, with a script for it.
            let files = crate::plugins::unpack::Files::from([
                (name.to_string(), code.as_bytes().to_vec()),
                ("a.luau".to_owned(), Vec::new()),
            ]);
            match crate::plugins::judge(&files) {
                Verdict::Ready => {}
                Verdict::Newer(asked) => {
                    return Err(format!(
                        "Not written: it asks for Muddie {asked}, and this one is {}.",
                        crate::plugins::version::CURRENT
                    ));
                }
                Verdict::Refused(why) => return Err(format!("Not written: {why}")),
            }
            let named = crate::plugins::named(code, &folder);
            if self.installed_named(&named) {
                return Err(taken(&named));
            }
        }
        crate::whole::put(&file, code).map_err(|error| error.to_string())?;
        self.find_plugins();
        self.load_scripts();
        self.note(&trf(
            "An AI wrote {0}, of the plugin {1}.",
            &[path, &folder],
        ));
        Ok(format!(
            "{path} is written, and the scripts run again. A plugin is switched on with plugin_set."
        ))
    }

    /// Takes a file of a plugin made here away, and runs the scripts again;
    /// its `plugin.toml`, the whole plugin.
    pub(super) fn remove_own_plugin(&mut self, path: &str) -> Result<String, String> {
        let (folder, file) = self.own_plugin_path(path)?;
        if !file.is_file() {
            return Err(format!("There is no {path}."));
        }
        let whole = file.file_name().is_some_and(|name| name == "plugin.toml");
        let gone = match whole {
            true => std::fs::remove_dir_all(file.parent().unwrap_or(&file)),
            false => std::fs::remove_file(&file),
        };
        gone.map_err(|error| error.to_string())?;
        self.find_plugins();
        self.load_scripts();
        let said = match whole {
            true => trf("An AI removed the plugin {0}.", &[&folder]),
            false => trf("An AI removed {0}, of the plugin {1}.", &[path, &folder]),
        };
        self.note(&said);
        Ok(match whole {
            true => {
                format!("The plugin {folder} is removed, all its files, and the scripts run again.")
            }
            false => format!("{path} is removed, and the scripts run again."),
        })
    }

    /// The files of the plugins made here, as `plugins/Name/file`.
    pub(super) fn own_plugin_files(&self) -> Vec<String> {
        let mine = (self.plugins.iter()).filter(|plugin| plugin.origin == Origin::Own);
        let mut files = Vec::new();
        for plugin in mine {
            let at = |file: &str| format!("{OWN}{}/{file}", plugin.id);
            files.extend(plugin.scripts.iter().map(|(name, _)| at(name)));
            let dir = (self.profiles.as_ref()).map(|profiles| profiles.own_plugins_dir());
            for kept in ["plugin.toml", "rules.toml"] {
                if dir
                    .as_ref()
                    .is_some_and(|dir| dir.join(&plugin.id).join(kept).is_file())
                {
                    files.push(at(kept));
                }
            }
        }
        files
    }

    /// The text of a file of a plugin made here.
    pub(super) fn own_plugin_text(&self, path: &str) -> Result<String, String> {
        let (_, file) = self.own_plugin_path(path)?;
        std::fs::read_to_string(file).map_err(|error| error.to_string())
    }
}
