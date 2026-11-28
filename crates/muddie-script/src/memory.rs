//! What the scripts keep: their variables and switches, and what the client
//! asks of them.

use super::*;

impl Engine {
    /// Keeps the values of `vars` in `file`, loading what it holds.
    pub fn use_memory_file(&mut self, file: PathBuf) {
        let loaded = match std::fs::read_to_string(&file) {
            Ok(text) => serde_json::from_str(&text).map_err(|error| error.to_string()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
            Err(error) => Err(error.to_string()),
        };
        let mut state = self.state.borrow_mut();
        match loaded {
            Ok(memory) => {
                state.memory = memory;
                state.memory_file = Some(file);
            }
            // Left unset, so the unreadable file is not overwritten.
            Err(error) => {
                let message = format!(
                    "remembered values not loaded from {}: {error}",
                    file.display()
                );
                state.actions.push(Action::Error(message));
            }
        }
    }

    /// The remembered values, by name, in alphabetical order.
    pub fn variables(&self) -> Vec<(String, serde_json::Value)> {
        let state = self.state.borrow();
        let mut all: Vec<(String, serde_json::Value)> = (state.memory.iter())
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        all.sort_by_key(|(name, _)| name.to_lowercase());
        all
    }

    /// How many values are remembered.
    pub fn variable_count(&self) -> usize {
        self.state.borrow().memory.len()
    }

    /// Remembers a value, or forgets it if given none, and saves.
    pub fn set_variable(
        &mut self,
        name: &str,
        value: Option<serde_json::Value>,
    ) -> Result<(), String> {
        if value.as_ref().is_some_and(|value| deeper_than(value, 64)) {
            return Err("a value too deep cannot be kept".to_owned());
        }
        let saved = self.state.borrow_mut().set_var(name, value);
        self.tell_changes();
        saved
    }

    /// What is switched off for the session.
    pub fn switches(&self) -> Switches {
        self.state.borrow().switches.clone()
    }

    /// Switches things on and off for the session, all at once.
    pub fn set_switches(&mut self, switches: Switches) {
        let mut state = self.state.borrow_mut();
        state.changed |= state.switches != switches;
        state.switches = switches;
    }

    /// Whether the modules asked for or the switches changed since this
    /// was last asked: what the frontend works out from them is then to be
    /// worked out again.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.state.borrow_mut().changed)
    }

    /// The tags there are: those anything carries, and those switched off.
    pub fn tags(&self) -> Vec<String> {
        self.state.borrow().tag_names()
    }

    /// Tells of the scripts there are, with what each is switched by: it
    /// is the frontend that runs them, and scripts list them.
    pub fn know_scripts(&mut self, scripts: Vec<Belongs>) {
        let mut state = self.state.borrow_mut();
        state.changed |= state.scripts != scripts;
        state.scripts = scripts;
    }

    /// Whether the map should be saved to a file, which it is unless a
    /// script chose otherwise with `map.persist = false`.
    pub fn persist_map(&self) -> bool {
        self.state.borrow().map_settings.persist.now() != Some(&false)
    }

    /// Tells scripts of the session, for `session`.
    pub fn know_session(&mut self, session: Session) {
        self.state.borrow_mut().session = session;
    }

    /// Tells scripts how many characters fit across and down the panel
    /// called `name`, for `panels.size`.
    pub fn set_panel_size(&mut self, name: &str, columns: u32, rows: u32) {
        let sizes = &mut self.state.borrow_mut().panel_sizes;
        sizes.insert(name.trim().to_lowercase(), (columns, rows));
    }
}

/// Whether `value` holds more than `most` tables, one in another, as no
/// value a script keeps may.
fn deeper_than(value: &serde_json::Value, most: usize) -> bool {
    let inner: Box<dyn Iterator<Item = &serde_json::Value>> = match value {
        serde_json::Value::Array(items) => Box::new(items.iter()),
        serde_json::Value::Object(items) => Box::new(items.values()),
        _ => return false,
    };
    most == 0 || inner.into_iter().any(|inner| deeper_than(inner, most - 1))
}

impl State {
    /// Sets a variable, or forgets it given none, the one way it is done,
    /// by a script, a rule, the editor or an AI: if that changes it, it is
    /// saved, and its handlers are to be told; set to what it was, nothing
    /// happens.
    pub(super) fn set_var(
        &mut self,
        name: &str,
        value: Option<serde_json::Value>,
    ) -> Result<(), String> {
        // However it is set: by a script, a rule or an AI.
        if name.is_empty() || name.chars().any(char::is_whitespace) {
            return Err(format!(
                "\"{name}\" is not a name a variable can have: a word, as hp_max"
            ));
        }
        if self.memory.get(name) == value.as_ref() {
            return Ok(());
        }
        match value {
            Some(value) => drop(self.memory.insert(name.to_owned(), value)),
            None => drop(self.memory.remove(name)),
        }
        self.var_changed(name);
        self.save_memory()
    }

    /// Notes that a variable changed, for its handlers to be told.
    pub(super) fn var_changed(&mut self, name: &str) {
        if !self.vars_changed.iter().any(|known| known == name) {
            self.vars_changed.push(name.to_owned());
        }
    }
}
