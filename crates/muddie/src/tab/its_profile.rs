//! What a session takes from its profile, and gives back to it. The
//! profile is edited in the settings, on what is saved of it; a session
//! playing with it takes what changed as it is saved.

use super::*;

impl Tab {
    /// The profile this session plays with, if it has one.
    pub fn profile_name(&self) -> Option<&str> {
        self.profile.as_deref()
    }

    /// Whether this session plays with the profile of this name.
    pub fn uses_profile(&self, name: &str) -> bool {
        self.profile.as_deref() == Some(name)
    }

    /// Whether it is connected.
    pub fn is_connected(&self) -> bool {
        self.connection.is_some()
    }

    /// The profile as this session has it.
    pub(super) fn profile_now(&self) -> Option<Profile> {
        self.config.to_profile(&self.language.chosen)
    }

    /// Whether connecting again would apply a pending profile change.
    pub fn connection_outdated(&self) -> bool {
        self.connection.as_ref().is_some_and(|live| {
            live.target.host != self.config.host.trim()
                || Some(live.target.port) != self.config.parsed_port()
                || live.target.tls != self.config.tls
                || live.target.verify_certificate != self.config.verify_certificate
                || live.encoding != self.config.encoding.trim()
                || live.character != self.config.character.trim()
        })
    }

    /// Takes what its profile has now, as the settings saved it: where to
    /// connect, how the session goes, and its plugins, run or stopped as
    /// they were switched.
    pub fn adopt_profile(&mut self, profile: &Profile) {
        let switched: Vec<(crate::plugins::Plugin, bool)> = (self.plugins.iter())
            .map(|plugin| {
                let on = plugin.is_on(&profile.plugins_on, &profile.plugins_off);
                (plugin.clone(), on)
            })
            .filter(|(plugin, on)| self.plugin_on(plugin) != *on)
            .collect();
        self.take_profile(profile);
        self.speak_the_language();
        for (plugin, on) in switched {
            self.run_plugin(&plugin, on);
        }
    }

    /// What a profile has, put in the session: the one way it is taken.
    fn take_profile(&mut self, profile: &Profile) {
        self.config.adopt(profile);
        self.language.chosen.clone_from(&profile.language);
    }

    /// Its profile was given another name, and went with all it has.
    pub fn profile_renamed(&mut self, to: &str) {
        self.profile = Some(to.to_owned());
        self.reopen_profile_map();
        // Its remembered values are now in the new folder.
        self.load_scripts();
        self.welcome_profiles = None;
    }

    /// The saved profiles changed: the welcome screen lists them again.
    pub fn profiles_changed(&mut self) {
        self.welcome_profiles = None;
    }

    /// The settings its scripts set since it was last asked.
    pub fn take_settings_set(&mut self) -> Vec<(String, String, serde_json::Value)> {
        std::mem::take(&mut self.settings_set)
    }

    /// Whether the session wrote its profile since this was last asked.
    pub fn take_profile_written(&mut self) -> bool {
        std::mem::take(&mut self.profile_written)
    }

    /// This session says nothing aloud, ever: one kept out of sight.
    pub fn silence(&mut self) {
        self.voice.silence();
    }

    /// Takes the saved profile of this name, without connecting: for what
    /// is done with the profile from outside its sessions.
    pub fn play_quietly(&mut self, name: &str) {
        self.select_profile(Some(name.to_owned()));
    }

    /// Plays with the saved profile of this name, and connects.
    pub fn play(&mut self, name: &str, ctx: &egui::Context) {
        if self.select_profile(Some(name.to_owned())) {
            self.connect(ctx);
        }
    }

    /// A name to keep this session under: the MUD's, as its address has
    /// it, or a plain one.
    pub fn suggested_profile_name(&self) -> String {
        let host = self.config.host.trim().trim_start_matches("www.");
        let first = host.split('.').next().unwrap_or_default();
        let named: String = first
            .chars()
            .filter(|ch| ch.is_alphanumeric() || *ch == '-')
            .collect();
        let mut letters = named.chars();
        match letters.next() {
            Some(initial) => initial.to_uppercase().chain(letters).collect(),
            None => tr("New profile").to_owned(),
        }
    }

    /// Saves this session, which has no profile, as one of this name.
    pub fn save_as_profile(&mut self, name: &str) -> Result<(), String> {
        let profiles = self.profiles.as_ref().ok_or_else(|| {
            tr("Profiles cannot be saved: no configuration folder was found.").to_owned()
        })?;
        let profile = self
            .profile_now()
            .ok_or_else(|| tr("The port must be a number from 1 to 65535.").to_owned())?;
        profiles
            .save(name, &profile)
            .map_err(|error| trf("Could not save the profile: {0}", &[&error]))?;
        self.profile_written = true;
        self.profile = Some(name.to_owned());
        self.load_scripts();
        self.welcome_profiles = None;
        self.note(&trf("Profile {0} saved.", &[name]));
        Ok(())
    }

    /// What the client said since the message of this number, to be
    /// said again elsewhere: as that of a session kept for a profile.
    pub fn said_since(&self, since: u64) -> Vec<(String, bool)> {
        (self.messages.list.iter())
            .filter(|message| message.serial > since)
            .map(|message| (message.text.clone(), message.problem))
            .collect()
    }

    /// How many messages the client said in this session.
    pub fn said_count(&self) -> u64 {
        self.messages.said
    }

    /// Says again what another session said.
    pub fn say_again(&mut self, text: &str, problem: bool) {
        self.say(text, problem);
    }
}

impl Tab {
    /// Switches to a saved profile, or to none. Returns false if the
    /// profile could not be loaded.
    pub(super) fn select_profile(&mut self, name: Option<String>) -> bool {
        let loaded = match (&name, &self.profiles) {
            (Some(name), Some(profiles)) => profiles.load(name).map(Some),
            (Some(_), None) => Err("no configuration folder was found".to_owned()),
            (None, _) => Ok(None),
        };
        let profile = match loaded {
            Ok(profile) => profile,
            Err(error) => {
                self.refuse(&trf(
                    "Could not load the profile: {0}",
                    &[&error.to_string()],
                ));
                return false;
            }
        };
        // What was about to be connected to is not what it is now.
        self.stop_waiting_for_plugins();
        // Another profile is its own: what a session with none kept goes
        // only into one it is saved as.
        self.variables_passing = false;
        // Its plugins run as it says once its scripts are loaded, below.
        if let Some(profile) = profile {
            self.take_profile(&profile);
        } else {
            self.config.clear_profile_extras();
        }
        self.plugin_offer = None;
        self.profile = name;
        self.load_layout();
        self.load_scripts();
        true
    }

    /// Saves one change of the profile in use, if there is one, as `change`
    /// makes it: what else is saved stays as it is, and what is being
    /// typed in the connection's form is not this one's to save.
    pub(super) fn keep_in_profile(&mut self, change: impl FnOnce(&mut Profile)) {
        let (Some(profiles), Some(name)) = (&self.profiles, &self.profile) else {
            return;
        };
        let saved = profiles.load(name).and_then(|mut profile| {
            change(&mut profile);
            (profiles.save(name, &profile)).map_err(|error| error.to_string())
        });
        match saved {
            Ok(()) => self.profile_written = true,
            Err(error) => self.refuse(&trf("Could not save the profile: {0}", &[&error])),
        }
    }
}

#[cfg(test)]
mod port_and_rename_tests {
    use super::*;

    #[test]
    fn port_zero_is_rejected_in_profile_and_connection() {
        let ctx = egui::Context::default();
        let startup = Startup {
            profiles: None,
            profile: None,
            target: None,
            speech: false,
            scripts: Vec::new(),
            download: Default::default(),
        };
        let settings = Settings::default();
        let speech = crate::voice::SharedSpeech::default();
        let mut tab = Tab::new(&ctx, startup, &settings, speech);
        tab.config.host = "example.org".into();
        tab.config.port = "0".into();
        assert!(tab.profile_now().is_none());
        tab.connect(&ctx);
        assert!(tab.connection.is_none());
    }
}
