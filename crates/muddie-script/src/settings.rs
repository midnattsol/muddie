//! What a plugin lets the player choose, declared, and what it keeps for
//! itself: `settings` and `store`. Each plugin, or each script of the
//! player's that is of none, has its own, kept in the profile apart from
//! the player's variables. Its settings are listed for the player and the
//! player's AI, with what each may be, and checked as they are changed by
//! anyone.

use super::*;

/// The kinds a setting is of.
const KINDS: [&str; 5] = ["switch", "choice", "number", "text", "secret"];

/// A setting a script declared.
#[derive(Debug, Clone)]
pub(crate) struct Declared {
    pub(crate) owner: String,
    pub(crate) group: String,
    pub(crate) name: String,
    pub(crate) kind: String,
    pub(crate) label: Vec<(String, String)>,
    pub(crate) about: Vec<(String, String)>,
    pub(crate) default: serde_json::Value,
    /// For a choice: each value, with what it is called.
    pub(crate) choices: Vec<(String, Vec<(String, String)>)>,
    /// For a number: the least, the most, and how much a step is.
    pub(crate) range: Option<(f64, f64, f64)>,
}

/// A setting as the player and the AI are told of it.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingShown {
    /// The plugin it is of, or the place of the script.
    pub group: String,
    pub name: String,
    /// `switch`, `choice`, `number`, `text` or `secret`.
    pub kind: String,
    pub label: String,
    pub about: String,
    /// What it is now; of a secret, only whether it is set.
    pub value: serde_json::Value,
    /// For a choice: each value, with what it is called.
    pub choices: Vec<(String, String)>,
    /// For a number: the least, the most, and a step.
    pub range: Option<(f64, f64, f64)>,
}

impl Declared {
    /// Whether `value` is one this setting may be: what is wrong if not.
    fn check(&self, value: &serde_json::Value) -> Result<(), String> {
        let name = &self.name;
        match (self.kind.as_str(), value) {
            ("switch", serde_json::Value::Bool(_))
            | ("text" | "secret", serde_json::Value::String(_)) => Ok(()),
            ("choice", serde_json::Value::String(chosen)) => {
                match self.choices.iter().any(|(known, _)| known == chosen) {
                    true => Ok(()),
                    false => {
                        let all: Vec<&str> = self
                            .choices
                            .iter()
                            .map(|(known, _)| known.as_str())
                            .collect();
                        Err(format!("{name} is one of {}, not {chosen}", all.join(", ")))
                    }
                }
            }
            ("number", serde_json::Value::Number(number)) => {
                let number = number.as_f64().unwrap_or(f64::NAN);
                let (least, most, step) = self.range.unwrap_or((f64::MIN, f64::MAX, 1.0));
                let steps = (number - least) / step;
                let on_a_step = (steps - steps.round()).abs() < 1e-6;
                match number.is_finite() && (least..=most).contains(&number) && on_a_step {
                    true => Ok(()),
                    false => Err(format!(
                        "{name} is a number from {least} to {most}, in steps of {step}"
                    )),
                }
            }
            (kind, _) => Err(format!(
                "{name} is a {}",
                match kind {
                    "switch" => "switch, true or false",
                    "choice" => "choice, a text",
                    "number" => "number",
                    "secret" => "secret, a text",
                    _ => "text",
                }
            )),
        }
    }

    fn shown(&self, value: serde_json::Value) -> SettingShown {
        let said = |texts: &[(String, String)]| in_interface_language(texts).unwrap_or_default();
        SettingShown {
            group: self.group.clone(),
            name: self.name.clone(),
            kind: self.kind.clone(),
            label: said(&self.label),
            about: said(&self.about),
            value,
            choices: (self.choices.iter())
                .map(|(value, label)| (value.clone(), said(label)))
                .collect(),
            range: self.range,
        }
    }
}

impl State {
    /// Whose the script running's settings and store are: its plugin's, or
    /// else its own, by its place.
    pub(crate) fn group(&self) -> String {
        match self.script_places.get(&self.owner) {
            Some((_, Some(plugin))) => plugin.clone(),
            Some((place, None)) => place.clone(),
            None => crate::owner_of(Path::new(&self.owner)),
        }
    }

    /// What `group` keeps under `part`, `settings` or `store`.
    fn kept(&self, group: &str, part: &str) -> Option<&serde_json::Map<String, serde_json::Value>> {
        self.plugin_data.get(group)?.get(part)?.as_object()
    }

    pub(crate) fn keep(
        &mut self,
        group: &str,
        part: &str,
        name: &str,
        value: Option<serde_json::Value>,
    ) -> Result<(), String> {
        let groups = &mut self.plugin_data;
        let mine = groups
            .entry(group.to_owned())
            .or_insert_with(|| serde_json::json!({}));
        let kept = mine
            .as_object_mut()
            .ok_or("not a table")?
            .entry(part.to_owned())
            .or_insert_with(|| serde_json::json!({}));
        let kept = kept.as_object_mut().ok_or("not a table")?;
        match value {
            Some(value) => drop(kept.insert(name.to_owned(), value)),
            None => drop(kept.remove(name)),
        }
        self.save_plugin_data()
    }

    pub(crate) fn save_plugin_data(&self) -> Result<(), String> {
        let Some(file) = &self.plugin_file else {
            return Ok(());
        };
        let text =
            serde_json::to_string_pretty(&self.plugin_data).map_err(|error| error.to_string())?;
        // Its own, as another Muddie open may be writing the same file.
        let temporary = file.with_extension(format!("json.{}.tmp", std::process::id()));
        std::fs::write(&temporary, text)
            .and_then(|()| std::fs::rename(&temporary, file))
            .map_err(|error| format!("could not save {}: {error}", file.display()))
    }

    /// The setting of `group` called `name`, if it was declared.
    /// Several scripts of one plugin may declare it: the last to do so,
    /// and when it goes, the one before.
    fn declared(&self, group: &str, name: &str) -> Option<&Declared> {
        (self.declared_settings.iter())
            .rev()
            .find(|known| known.group == group && known.name == name)
    }

    /// What a setting is now: as it was chosen, else its default.
    fn setting_now(&self, declared: &Declared) -> serde_json::Value {
        if declared.kind == "secret" {
            return serde_json::json!(self.secret_now(&declared.group, &declared.name));
        }
        (self.kept(&declared.group, "settings"))
            .and_then(|kept| kept.get(&declared.name))
            .filter(|value| declared.check(value).is_ok())
            .cloned()
            .unwrap_or_else(|| declared.default.clone())
    }

    /// Puts a setting to `value`, checked, kept, and its handlers to be
    /// told if that changes it.
    pub(crate) fn put_setting(
        &mut self,
        group: &str,
        name: &str,
        value: serde_json::Value,
    ) -> Result<(), String> {
        let declared = self
            .declared(group, name)
            .ok_or_else(|| format!("{group} has no setting {name}"))?
            .clone();
        if declared.kind == "secret" {
            declared
                .check(&value)
                .or_else(|why| value.is_null().then_some(()).ok_or(why))?;
            let value = value.as_str().map(str::to_owned);
            if self.keep_secret(group, name, value)? {
                let changed = (group.to_owned(), name.to_owned());
                if !self.settings_changed.contains(&changed) {
                    self.settings_changed.push(changed);
                }
            }
            return Ok(());
        }
        // Nothing forgets what was chosen: it is as it is until chosen.
        let before = self.setting_now(&declared);
        let kept = match value {
            serde_json::Value::Null => None,
            value => {
                declared.check(&value)?;
                Some(value)
            }
        };
        let now = kept.clone().unwrap_or_else(|| declared.default.clone());
        let chosen = (self.kept(group, "settings")).is_some_and(|kept| kept.contains_key(name));
        if same(&before, &now) && (kept.is_some() || !chosen) {
            return Ok(());
        }
        self.keep(group, "settings", name, kept)?;
        if same(&before, &now) {
            return Ok(());
        }
        let changed = (group.to_owned(), name.to_owned());
        if !self.settings_changed.contains(&changed) {
            self.settings_changed.push(changed);
        }
        Ok(())
    }
}

/// Whether two values are the same setting: 3 and 3.0 are.
fn same(one: &serde_json::Value, other: &serde_json::Value) -> bool {
    match (one.as_f64(), other.as_f64()) {
        (Some(one), Some(other)) => one == other,
        _ => one == other,
    }
}

/// The key handlers of a setting are kept by.
pub(crate) fn setting_key(group: &str, name: &str) -> String {
    format!("setting {group}.{name}")
}

impl Engine {
    /// Keeps the plugins' settings and stores in `file`, loading what it
    /// holds; one that cannot be read is left, and said.
    pub fn use_plugins_file(&mut self, file: PathBuf) {
        let loaded = match std::fs::read_to_string(&file) {
            Ok(text) => serde_json::from_str(&text).map_err(|error| error.to_string()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
            Err(error) => Err(error.to_string()),
        };
        let mut state = self.state.borrow_mut();
        match loaded {
            Ok(data) => {
                state.plugin_data = data;
                state.plugin_file = Some(file);
            }
            Err(error) => state.actions.push(Action::Error(format!(
                "the plugins' settings were not loaded from {}: {error}",
                file.display()
            ))),
        }
    }

    /// What the plugins keep, their settings and stores, to be carried to
    /// a runtime that follows this one.
    pub fn plugin_data(&self) -> serde_json::Map<String, serde_json::Value> {
        self.state.borrow().plugin_data.clone()
    }

    /// Takes what a runtime before kept of the plugins, for each plugin of
    /// which this one keeps nothing yet; and saves it, if it has a file.
    pub fn take_plugin_data(&mut self, before: serde_json::Map<String, serde_json::Value>) {
        let mut state = self.state.borrow_mut();
        let mut taken = false;
        for (group, kept) in before {
            if !state.plugin_data.contains_key(&group) {
                state.plugin_data.insert(group, kept);
                taken = true;
            }
        }
        if taken && let Err(error) = state.save_plugin_data() {
            state.actions.push(Action::Error(error));
        }
    }

    /// The settings the scripts running declared, each as it is now.
    pub fn settings_declared(&self) -> Vec<SettingShown> {
        let state = self.state.borrow();
        // A secret, only whether it is set.
        (state.declared_settings.iter())
            .map(|declared| match declared.kind.as_str() {
                "secret" => declared.shown(serde_json::json!(
                    !state.secret_now(&declared.group, &declared.name).is_empty()
                )),
                _ => declared.shown(state.setting_now(declared)),
            })
            .collect()
    }

    /// Changes a setting of `group`, as the player or the AI chooses: what
    /// is wrong if it may not be so.
    pub fn change_setting(
        &mut self,
        group: &str,
        name: &str,
        value: serde_json::Value,
    ) -> Result<(), String> {
        self.state.borrow_mut().put_setting(group, name, value)?;
        self.tell_changes();
        Ok(())
    }

    /// Tells the handlers of the settings changed.
    pub(crate) fn tell_settings_changed(&self, changed: Vec<(String, String)>) {
        for (group, name) in changed {
            let (group, name) = (group.as_str(), name.as_str());
            let listeners = self.state.borrow().listeners(&setting_key(group, name));
            let value = {
                let state = self.state.borrow();
                state
                    .declared(group, name)
                    .map(|declared| state.setting_now(declared))
            };
            let value = (value.map(|value| self.lua.to_value(&value)).transpose())
                .ok()
                .flatten()
                .unwrap_or(Value::Nil);
            for (id, owner, callback) in listeners {
                if self.state.borrow().runs(id) {
                    self.as_made(id, &owner, || self.call(&callback, (value.clone(), name)));
                }
            }
        }
    }
}

pub(crate) fn install(lua: &Lua, state: &Rc<RefCell<State>>) -> mlua::Result<()> {
    install_settings(lua, state)?;
    install_store(lua, state)
}

fn install_settings(lua: &Lua, state: &Rc<RefCell<State>>) -> mlua::Result<()> {
    let settings = lua.create_table()?;
    let shared = Rc::clone(state);
    settings.raw_set(
        "define",
        lua.create_function(move |lua, (name, spec): (String, Table)| {
            crate::api::named(&name, "a setting")?;
            if name == "define" {
                return Err(mlua::Error::runtime("a setting cannot be called define"));
            }
            let declared = declared_of(&shared.borrow(), &name, &spec)?;
            let mut state = shared.borrow_mut();
            // Its own declared again is replaced; another script's stays.
            state.declared_settings.retain(|known| {
                known.group != declared.group || known.name != name || known.owner != declared.owner
            });
            if declared.kind == "secret" {
                state.load_secret(&declared.group, &name);
            }
            let now = state.setting_now(&declared);
            state.declared_settings.push(declared);
            lua.to_value(&now)
        })?,
    )?;
    let meta = lua.create_table()?;
    let shared = Rc::clone(state);
    meta.set(
        "__index",
        lua.create_function(move |lua, (_, name): (Table, String)| {
            let state = shared.borrow();
            let group = state.group();
            let declared = state.declared(&group, &name).ok_or_else(|| {
                mlua::Error::runtime(format!(
                    "there is no setting {name}: declare it with settings.define"
                ))
            })?;
            lua.to_value(&state.setting_now(declared))
        })?,
    )?;
    let shared = Rc::clone(state);
    meta.set(
        "__newindex",
        lua.create_function(move |_, (_, name, value): (Table, String, Value)| {
            let json = serde_json::to_value(&value).map_err(mlua::Error::runtime)?;
            let mut state = shared.borrow_mut();
            let group = state.group();
            let pair = (group.clone(), name.clone());
            let told = state.settings_changed.contains(&pair);
            (state.put_setting(&group, &name, json.clone())).map_err(mlua::Error::runtime)?;
            // Only what changed: two sessions never send it back and forth.
            if !told && state.settings_changed.contains(&pair) {
                state.actions.push(Action::SettingSet {
                    group,
                    name,
                    value: json,
                });
            }
            Ok(())
        })?,
    )?;
    settings.set_metatable(Some(meta))?;
    lua.globals().set("settings", settings)
}

fn install_store(lua: &Lua, state: &Rc<RefCell<State>>) -> mlua::Result<()> {
    let store = lua.create_table()?;
    let meta = lua.create_table()?;
    let shared = Rc::clone(state);
    meta.set(
        "__index",
        lua.create_function(move |lua, (_, name): (Table, String)| {
            let state = shared.borrow();
            let kept = state
                .kept(&state.group(), "store")
                .and_then(|kept| kept.get(&name));
            match kept {
                Some(value) => lua.to_value(value),
                None => Ok(Value::Nil),
            }
        })?,
    )?;
    let shared = Rc::clone(state);
    meta.set(
        "__newindex",
        lua.create_function(move |_, (_, name, value): (Table, String, Value)| {
            keepable(&value).map_err(|why| mlua::Error::runtime(format!("store.{name}: {why}")))?;
            let json = match value {
                Value::Nil => None,
                value => Some(serde_json::to_value(&value).map_err(mlua::Error::runtime)?),
            };
            let mut state = shared.borrow_mut();
            let group = state.group();
            state
                .keep(&group, "store", &name, json)
                .map_err(mlua::Error::runtime)
        })?,
    )?;
    let shared = Rc::clone(state);
    meta.set(
        "__iter",
        lua.create_function(move |lua, _: Table| {
            let state = shared.borrow();
            let kept = state
                .kept(&state.group(), "store")
                .cloned()
                .unwrap_or_default();
            let next: Function = lua.globals().get("next")?;
            Ok((next, lua.to_value(&serde_json::Value::Object(kept))?))
        })?,
    )?;
    store.set_metatable(Some(meta))?;
    lua.globals().set("store", store)
}

/// A setting as `spec` declares it, checked.
/// What a setting is until chosen; a secret, empty, as the player's alone:
/// none comes with the plugin.
fn default_of(kind: &str, spec: &Table) -> mlua::Result<serde_json::Value> {
    let default =
        serde_json::to_value(spec.get::<Value>("default")?).map_err(mlua::Error::runtime)?;
    match (kind, default) {
        ("secret", serde_json::Value::Null) => Ok(serde_json::json!("")),
        ("secret", _) => Err(mlua::Error::runtime(
            "a secret has no default: only the player gives it",
        )),
        (_, default) => Ok(default),
    }
}

fn declared_of(state: &State, name: &str, spec: &Table) -> mlua::Result<Declared> {
    only(
        Some(spec),
        &[
            "kind", "label", "about", "default", "choices", "min", "max", "step",
        ],
    )?;
    let kind: String = spec.get::<Option<String>>("kind")?.unwrap_or_default();
    if !KINDS.contains(&kind.as_str()) {
        return Err(mlua::Error::runtime(format!(
            "a setting's kind is switch, choice, number, text or secret, not {kind}"
        )));
    }
    let label = match spec.get::<Value>("label")? {
        Value::Nil => Vec::new(),
        label => texts_of(label)?,
    };
    if label.is_empty() {
        return Err(mlua::Error::runtime(
            "a setting needs a label, for the player to read",
        ));
    }
    let about = match spec.get::<Value>("about")? {
        Value::Nil => Vec::new(),
        about => texts_of(about)?,
    };
    let mut choices = Vec::new();
    if kind == "choice" {
        let given: Table = spec
            .get::<Option<Table>>("choices")?
            .ok_or_else(|| mlua::Error::runtime("a choice needs its choices"))?;
        for choice in given.sequence_values::<Table>() {
            let choice = choice?;
            only(Some(&choice), &["value", "label"])?;
            let value: String = choice.get("value")?;
            choices.push((value, texts_of(choice.get::<Value>("label")?)?));
        }
    } else if spec.contains_key("choices")? {
        return Err(mlua::Error::runtime(
            "choices are for a setting of the kind choice",
        ));
    }
    let range = match kind.as_str() {
        "number" => {
            let number = |key: &str| spec.get::<Option<f64>>(key);
            let (least, most) = (number("min")?, number("max")?);
            let (Some(least), Some(most)) = (least, most) else {
                return Err(mlua::Error::runtime("a number needs its min and max"));
            };
            let step = number("step")?.unwrap_or(1.0);
            if !(step > 0.0 && step.is_finite() && least <= most) {
                return Err(mlua::Error::runtime(
                    "a number's step is more than 0, and its min no more than its max",
                ));
            }
            Some((least, most, step))
        }
        _ => None,
    };
    let default = default_of(&kind, spec)?;
    let declared = Declared {
        owner: state.owner.clone(),
        group: state.group(),
        name: name.to_owned(),
        kind,
        label,
        about,
        default,
        choices,
        range,
    };
    declared
        .check(&declared.default)
        .map_err(|why| mlua::Error::runtime(format!("its default: {why}")))?;
    Ok(declared)
}
