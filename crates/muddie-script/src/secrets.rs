//! Settings of the kind `secret`, as a token for a service: kept by the
//! frontend where it keeps passwords, never in the plugins' file, and
//! shown to the player and the AI only as set or not.

use super::*;

/// Where the frontend keeps secrets: by a key of the group and name.
pub trait Secrets {
    /// The secret kept under `key`, if one is.
    fn get(&self, key: &str) -> Result<Option<String>, String>;
    /// Keeps `value` under `key`, or forgets it given none.
    fn set(&self, key: &str, value: Option<&str>) -> Result<(), String>;
}

/// The key a secret is kept by.
fn key(group: &str, name: &str) -> String {
    format!("{group}/{name}")
}

impl State {
    /// A secret as it is now: as it was given, else empty.
    pub(crate) fn secret_now(&self, group: &str, name: &str) -> String {
        (self.secrets.get(&key(group, name)).cloned()).unwrap_or_default()
    }

    /// Reads a secret declared, from where it is kept, once.
    pub(crate) fn load_secret(&mut self, group: &str, name: &str) {
        let key = key(group, name);
        if self.secrets.contains_key(&key) {
            return;
        }
        let found = match &self.secret_keeper {
            Some(keeper) => keeper.get(&key),
            None => Ok(None),
        };
        match found {
            Ok(Some(value)) => drop(self.secrets.insert(key, value)),
            Ok(None) => {}
            Err(error) => self.actions.push(Action::Error(format!(
                "the secret {key} could not be read: {error}"
            ))),
        }
    }

    /// Keeps a secret, or forgets it given none: whether it changed.
    pub(crate) fn keep_secret(
        &mut self,
        group: &str,
        name: &str,
        value: Option<String>,
    ) -> Result<bool, String> {
        let key = key(group, name);
        let value = value.filter(|value| !value.is_empty());
        if self.secrets.get(&key) == value.as_ref() {
            return Ok(false);
        }
        if let Some(keeper) = &self.secret_keeper {
            keeper.set(&key, value.as_deref())?;
        }
        // Which there are, never what, for the profile to move them with
        // it, or forget them with it.
        let listed = value.is_some().then_some(serde_json::json!(true));
        self.keep(group, "secrets", name, listed)?;
        match value {
            Some(value) => drop(self.secrets.insert(key, value)),
            None => drop(self.secrets.remove(&key)),
        }
        Ok(true)
    }
}

impl Engine {
    /// The secrets as they are now, to be carried to a runtime that follows
    /// this one, as [`Engine::plugin_data`] is.
    pub fn secrets(&self) -> HashMap<String, String> {
        self.state.borrow().secrets.clone()
    }

    /// Takes the secrets a runtime before kept, each this one does not
    /// have: into where it keeps them, as a session with no profile is
    /// saved as one.
    pub fn take_secrets(&mut self, before: HashMap<String, String>) {
        let mut state = self.state.borrow_mut();
        for (key, value) in before {
            let Some((group, name)) = key.rsplit_once('/') else {
                continue;
            };
            if state.secrets.contains_key(&key) {
                continue;
            }
            if let Err(error) = state.keep_secret(group, name, Some(value)) {
                state.actions.push(Action::Error(format!(
                    "the secret {key} could not be kept: {error}"
                )));
            }
        }
    }

    /// Keeps the secrets the scripts declare in `keeper`, as the profile's
    /// passwords are kept; without one, they last as long as the session.
    pub fn use_secrets(&mut self, keeper: Box<dyn Secrets>) {
        let mut state = self.state.borrow_mut();
        state.secret_keeper = Some(Rc::from(keeper));
        state.secrets.clear();
    }
}
