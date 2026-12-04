//! What an AI asks of a session through Muddie's MCP (crate::mcp): its
//! rules, its scripts and its plugins, read and changed as the player would
//! change them, checked the same way, and each change said.

use std::path::PathBuf;

use super::*;
use crate::rules::{Kind, RuleList, Ruled};

impl Tab {
    /// The scripts folder of the profile, which there must be.
    fn scripts_folder(&self) -> Result<PathBuf, String> {
        self.own_scripts_dir()
            .ok_or_else(|| "This session has no profile, so no scripts folder.".to_owned())
    }

    /// `path` inside the scripts folder, if it stays in it and is a script.
    /// None of the way is a link: one would lead out of it.
    fn script_path(&self, path: &str) -> Result<PathBuf, String> {
        if !crate::whole::inside(path.trim(), &["luau"]) {
            return Err(format!(
                "{path} is not a script inside the scripts folder: a path such as Folder/name.luau"
            ));
        }
        let folder = self.scripts_folder()?;
        let mut at = folder.clone();
        for part in std::path::Path::new(path.trim()) {
            at.push(part);
            if std::fs::symlink_metadata(&at).is_ok_and(|there| there.file_type().is_symlink()) {
                return Err(format!(
                    "{path} goes through a link, which may lead out of the scripts folder."
                ));
            }
        }
        Ok(at)
    }

    /// The scripts of the profile, by their paths inside its folder.
    pub(crate) fn scripts_listed(&self) -> Result<String, String> {
        let folder = self.scripts_folder()?;
        let own = self.own_plugin_files();
        // Its modules too, in lib, which are code to read and write.
        let files = match (&self.profiles, &self.profile) {
            (Some(profiles), Some(name)) => profiles.own_scripts(name),
            _ => Vec::new(),
        };
        let mut listed: Vec<String> = (files.into_iter())
            .filter_map(|path| {
                let inside = path.strip_prefix(&folder).ok()?;
                Some(inside.to_string_lossy().replace('\\', "/"))
            })
            .collect();
        listed.sort();
        listed.extend(own);
        Ok(match listed.is_empty() {
            true => "There are no scripts yet.".to_owned(),
            false => listed.join("\n"),
        })
    }

    pub(crate) fn script_text(&self, path: &str) -> Result<String, String> {
        if path.trim().starts_with(own_plugins::OWN) {
            return self.own_plugin_text(path);
        }
        std::fs::read_to_string(self.script_path(path)?).map_err(|error| error.to_string())
    }

    /// Writes a script, if its code compiles, and runs the scripts again.
    pub(crate) fn write_script(&mut self, path: &str, code: &str) -> Result<String, String> {
        if path.trim().starts_with(own_plugins::OWN) {
            return self.write_own_plugin(path, code);
        }
        let file = self.script_path(path)?;
        // A plugin's folder is the plugin's: a script there would run as
        // it, and be lost when the plugin is brought up to date.
        let first = path.trim().split('/').next().unwrap_or_default();
        if path.trim().contains('/')
            && self
                .plugins()
                .iter()
                .any(|plugin| plugin.folder().eq_ignore_ascii_case(first))
        {
            return Err(format!(
                "{first} is a plugin's folder: its scripts are its own. Write yours elsewhere."
            ));
        }
        if let Some((line, error)) = self.scripts.check(code) {
            return Err(format!("Not written: line {line}: {error}"));
        }
        crate::whole::put(&file, code).map_err(|error| error.to_string())?;
        self.load_scripts();
        self.note(&trf("An AI wrote the script {0}.", &[path]));
        Ok(format!("{path} is written, and the scripts run again."))
    }

    /// Takes a script away, and runs the scripts again: never one of a
    /// plugin's folder, which is the plugin's.
    pub(crate) fn remove_script(&mut self, path: &str) -> Result<String, String> {
        if path.trim().starts_with(own_plugins::OWN) {
            return self.remove_own_plugin(path);
        }
        let file = self.script_path(path)?;
        let first = path.trim().split('/').next().unwrap_or_default();
        if path.trim().contains('/')
            && (self.plugins().iter()).any(|plugin| plugin.folder().eq_ignore_ascii_case(first))
        {
            return Err(format!(
                "{first} is a plugin's folder: its scripts are its own."
            ));
        }
        if !file.is_file() {
            return Err(format!("There is no script {path}."));
        }
        std::fs::remove_file(&file).map_err(|error| error.to_string())?;
        self.load_scripts();
        self.note(&trf("An AI removed the script {0}.", &[path]));
        Ok(format!(
            "{path} is removed, and the scripts run again: what they kept only in memory, not in variables, starts afresh."
        ))
    }

    /// The last `count` lines of the output, as they are on screen: what
    /// the game sent, and what Muddie and the scripts said.
    pub(crate) fn output_lines(&self, count: usize) -> String {
        let total = self.output.len();
        let lines: Vec<&str> = ((total.saturating_sub(count))..total)
            .map(|index| self.output.text(index))
            .collect();
        match lines.is_empty() {
            true => "Nothing has been shown yet.".to_owned(),
            false => lines.join("\n"),
        }
    }

    /// The plugins there are, and which are on.
    pub(crate) fn plugins_listed(&self) -> String {
        let listed: Vec<String> = (self.plugins().iter())
            .map(|plugin| {
                let on = if self.plugin_on(plugin) { "on" } else { "off" };
                format!(
                    "{} ({on}): {}",
                    plugin.shown_name(),
                    plugin.about_and_version()
                )
            })
            .collect();
        match listed.is_empty() {
            true => "There are no plugins.".to_owned(),
            false => listed.join("\n"),
        }
    }

    /// A plugin, with what it lets choose: each setting, what it is now,
    /// and what it may be.
    pub(crate) fn plugin_text(&self, name: &str) -> Result<String, String> {
        let plugin = self
            .plugin(name)
            .ok_or_else(|| format!("There is no plugin {name}."))?;
        let on = if self.plugin_on(&plugin) { "on" } else { "off" };
        let mut lines = vec![format!(
            "{} ({on}): {}",
            plugin.shown_name(),
            plugin.about_and_version()
        )];
        let settings: Vec<muddie_script::SettingShown> = (self.plugin_settings().into_iter())
            .filter(|setting| setting.group == plugin.folder())
            .collect();
        if settings.is_empty() {
            lines.push("It lets nothing be chosen, or it is off.".to_owned());
        }
        for setting in settings {
            let may = match setting.kind.as_str() {
                "switch" => "true or false".to_owned(),
                "choice" => (setting.choices.iter())
                    .map(|(value, said)| format!("{value} ({said})"))
                    .collect::<Vec<_>>()
                    .join(", "),
                "number" => {
                    let (least, most, step) = setting.range.unwrap_or_default();
                    format!("a number from {least} to {most}, in steps of {step}")
                }
                _ => "a text".to_owned(),
            };
            let about = match setting.about.is_empty() {
                true => String::new(),
                false => format!(" — {}", setting.about),
            };
            lines.push(format!(
                "{}: {} = {}; may be {may}{about}",
                setting.name, setting.label, setting.value
            ));
        }
        Ok(lines.join("\n"))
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
fn kind_of(name: &str) -> Result<Kind, String> {
    match serde_json::from_value(serde_json::Value::String(name.trim().to_owned())) {
        Ok(Kind::Script) | Err(_) => Err(format!(
            "There is no kind of rule {name}: trigger, alias, macro, timer or gauge."
        )),
        Ok(kind) => Ok(kind),
    }
}

/// What rules.toml calls a kind of rule.
fn kind_name(kind: Kind) -> String {
    (serde_json::to_value(kind).ok())
        .and_then(|name| name.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Whether a rule with `title` in `folder` is the one asked for: the one
/// way a rule is told from the others here.
fn is_it(title: &str, folder: &str, name: &str, wanted: &str) -> bool {
    title == name && folder.trim() == wanted.trim()
}

/// Where the rule called `name` in `folder` is among `list`.
fn position(list: &dyn RuleList, name: &str, folder: &str) -> Option<usize> {
    (0..list.len()).find(|&at| is_it(&list.title(at), list.folder(at), name, folder))
}

/// Puts `rule` among `list`, in place of the one of its name and folder,
/// or last. Whether it took one's place.
fn put_one<R: Ruled + Clone>(list: &mut Vec<R>, rule: &R) -> bool {
    let found = (list.iter())
        .position(|known| is_it(&known.title(), known.folder(), &rule.title(), rule.folder()));
    match found {
        Some(at) => list[at] = rule.clone(),
        None => list.push(rule.clone()),
    }
    found.is_some()
}

/// The one of `list` in `folder` called `name`, as its TOML.
fn one_of<R: Ruled + serde::Serialize>(
    list: &[R],
    name: &str,
    folder: &str,
) -> Option<Result<String, String>> {
    let found = list
        .iter()
        .find(|known| is_it(&known.title(), known.folder(), name, folder))?;
    Some(toml::to_string_pretty(found).map_err(|error| error.to_string()))
}

impl Tab {
    /// The rules of a kind, or of every kind: a line each, its kind, its
    /// folder and name, and whether it is on.
    pub(crate) fn rules_listed(&self, kind: Option<&str>) -> Result<String, String> {
        let kinds = match kind {
            Some(kind) => vec![kind_of(kind)?],
            None => Kind::ALL
                .into_iter()
                .filter(|kind| *kind != Kind::Script)
                .collect(),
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
                let kind = kind_name(kind);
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
            Kind::Trigger => one_of(&rules.triggers, name, folder),
            Kind::Alias => one_of(&rules.aliases, name, folder),
            Kind::Macro => one_of(&rules.macros, name, folder),
            Kind::Timer => one_of(&rules.timers, name, folder),
            _ => one_of(&rules.gauges, name, folder),
        };
        found.unwrap_or_else(|| Err(format!("There is no {kind} {name} there.")))
    }

    /// Puts one rule, as its TOML, in place of the one of its folder and
    /// name, or adds it: read first, saved, and run at once.
    pub(crate) fn put_rule(&mut self, kind: &str, text: &str) -> Result<String, String> {
        let check_luau = |luau: bool, code: &str| -> Result<(), String> {
            if luau && let Some((line, error)) = self.scripts.check(code) {
                return Err(format!("its Luau has an error on line {line}: {error}"));
            }
            Ok(())
        };
        match kind_of(kind)? {
            Kind::Trigger => checked::<crate::rules::Trigger>(text, TRIGGER_KEYS, |rule| {
                matching(&rule.when.pattern, &rule.when.regex_source())?;
                check_luau(rule.luau, &rule.code)
            }),
            Kind::Alias => checked::<crate::rules::Alias>(text, ALIAS_KEYS, |rule| {
                matching(&rule.when.pattern, &rule.when.regex_source())?;
                check_luau(rule.luau, &rule.code)
            }),
            Kind::Macro => checked::<crate::rules::Macro>(text, MACRO_KEYS, |rule| {
                muddie_script::bindable(&rule.when.key).map_err(|why| format!("its key {why}"))?;
                check_luau(rule.luau, &rule.code)
            }),
            Kind::Timer => checked::<crate::rules::Timer>(text, TIMER_KEYS, |rule| {
                if rule.when.tenths == 0 {
                    return Err("it needs seconds, more than none".to_owned());
                }
                check_luau(rule.luau, &rule.code)
            }),
            _ => checked::<crate::rules::Gauge>(text, GAUGE_KEYS, |rule| {
                if rule.name.trim().is_empty() {
                    return Err("it needs a name".to_owned());
                }
                if rule.value.trim().is_empty() {
                    return Err("it needs a value".to_owned());
                }
                Ok(())
            }),
        }
        .map_err(|why| format!("The {kind} cannot be put: {why}"))?;
        let replaced = match kind_of(kind)? {
            Kind::Trigger => self.put_kind(text, |rules| &mut rules.triggers),
            Kind::Alias => self.put_kind(text, |rules| &mut rules.aliases),
            Kind::Macro => self.put_kind(text, |rules| &mut rules.macros),
            Kind::Timer => self.put_kind(text, |rules| &mut rules.timers),
            _ => self.put_kind(text, |rules| &mut rules.gauges),
        }
        .map_err(|why| format!("The {kind} cannot be put: {why}"))?;
        let (title, replaced) = replaced;
        self.note(&trf(
            "An AI changed the rules: {0}.",
            &[&format!("{kind} {title}")],
        ));
        Ok(match replaced {
            true => format!("The {kind} was changed, and runs."),
            false => format!("The {kind} was added, and runs."),
        })
    }

    /// Puts a rule of the list `pick` gives, read from `text`, wherever the
    /// rules are: its name, and whether it took one's place.
    fn put_kind<R>(
        &mut self,
        text: &str,
        pick: fn(&mut Rules) -> &mut Vec<R>,
    ) -> Result<(String, bool), String>
    where
        R: Ruled + Clone + serde::de::DeserializeOwned,
    {
        let rule: R = toml::from_str(text).map_err(|error| error.to_string())?;
        let replaced = put_one(pick(&mut self.rules.clone()), &rule);
        match self.change_rules(|rules| {
            put_one(pick(rules), &rule);
        }) {
            true => Ok((rule.title(), replaced)),
            false => Err("the rules could not be saved".to_owned()),
        }
    }

    /// Takes away the rule of a kind in `folder` called `name`, wherever
    /// the rules are, found by its name in each.
    pub(crate) fn remove_rule(
        &mut self,
        kind: &str,
        name: &str,
        folder: &str,
    ) -> Result<String, String> {
        let kind_now = kind_of(kind)?;
        if (self.rules.list(kind_now))
            .and_then(|list| position(list, name, folder))
            .is_none()
        {
            return Err(format!("There is no {kind} {name} there."));
        }
        let kept = self.change_rules(|rules| {
            if let Some(list) = rules.list_mut(kind_now)
                && let Some(at) = position(list, name, folder)
            {
                list.remove(at);
            }
        });
        if !kept {
            return Err("The rules could not be saved.".to_owned());
        }
        self.note(&trf(
            "An AI took away from the rules: {0}.",
            &[&format!("{kind} {name}")],
        ));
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
        let (said, failed) = self.answer_of(|tab| {
            tab.run_luau(code);
        });
        self.note(tr("An AI ran Luau."));
        let said: Vec<String> = (said.into_iter()).map(|said| said.text).collect();
        let said = match said.is_empty() {
            true => "Run.".to_owned(),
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

const TRIGGER_KEYS: &[&str] = &[
    "name",
    "enabled",
    "folder",
    "tags",
    "send",
    "code",
    "luau",
    "pattern",
    "regex",
    "gag",
    "silence",
    "highlight",
    "speak",
    "sound",
    "panel",
];
const ALIAS_KEYS: &[&str] = &[
    "name", "enabled", "folder", "tags", "send", "code", "luau", "pattern", "regex",
];
const MACRO_KEYS: &[&str] = &[
    "name", "enabled", "folder", "tags", "send", "code", "luau", "key",
];
const TIMER_KEYS: &[&str] = &[
    "name", "enabled", "folder", "tags", "send", "code", "luau", "seconds", "repeat",
];
const GAUGE_KEYS: &[&str] = &[
    "name",
    "enabled",
    "folder",
    "tags",
    "value",
    "max",
    "colour",
    "kind",
    "off_colour",
    "steps",
    "aloud",
    "always",
    "panel",
    "shown_in",
];
const STEP_KEYS: &[&str] = &["under", "colour"];

/// Whether `text` is a rule of its kind as the editor would make it: of
/// keys it has, each it needs, and as `sound` says of what it is made of.
fn checked<R>(
    text: &str,
    known_keys: &[&str],
    sound: impl Fn(&R) -> Result<(), String>,
) -> Result<(), String>
where
    R: serde::de::DeserializeOwned + serde::Serialize,
{
    let given: toml::Table = toml::from_str(text).map_err(|error| error.to_string())?;
    if let Some((key, _)) = given
        .iter()
        .find(|(key, _)| !known_keys.contains(&key.as_str()))
    {
        return Err(format!("it has no {key}"));
    }
    if let Some(toml::Value::Array(steps)) = given.get("steps") {
        for step in steps {
            if let Some(table) = step.as_table()
                && let Some((key, _)) = table
                    .iter()
                    .find(|(key, _)| !STEP_KEYS.contains(&key.as_str()))
            {
                return Err(format!("steps has no {key}"));
            }
        }
    }
    let rule: R = given
        .clone()
        .try_into()
        .map_err(|error: toml::de::Error| error.to_string())?;
    let read = toml::Table::try_from(&rule).map_err(|error| error.to_string())?;
    if given.contains_key("seconds") || !read.contains_key("seconds") {
        return sound(&rule);
    }
    Err("it needs seconds".to_owned())
}

/// Whether a trigger's or an alias's pattern is there, and can be read.
fn matching(pattern: &str, source: &str) -> Result<(), String> {
    if pattern.trim().is_empty() {
        return Err("it needs a pattern".to_owned());
    }
    regex::Regex::new(source)
        .map(drop)
        .map_err(|error| format!("its pattern cannot be read: {error}"))
}

#[cfg(test)]
mod rule_validation_tests {
    use super::*;

    #[test]
    fn checked_rejects_unknown_falsy_empty_and_nested_keys() {
        let err = checked::<crate::rules::Trigger>(
            "pattern = \"hi\"\nbogus = \"\"\n",
            TRIGGER_KEYS,
            |_| Ok(()),
        )
        .unwrap_err();
        assert!(err.contains("bogus"), "{err}");

        let err = checked::<crate::rules::Trigger>(
            "pattern = \"hi\"\nnope = false\n",
            TRIGGER_KEYS,
            |_| Ok(()),
        )
        .unwrap_err();
        assert!(err.contains("nope"), "{err}");

        let err = checked::<crate::rules::Trigger>(
            "pattern = \"hi\"\nempty_list = []\n",
            TRIGGER_KEYS,
            |_| Ok(()),
        )
        .unwrap_err();
        assert!(err.contains("empty_list"), "{err}");

        let err = checked::<crate::rules::Gauge>(
            "name = \"HP\"\nvalue = \"Char.Vitals.hp\"\n[[steps]]\nunder = 30\ncolor = \"red\"\n",
            GAUGE_KEYS,
            |_| Ok(()),
        )
        .unwrap_err();
        assert!(err.contains("color"), "{err}");
    }
}
