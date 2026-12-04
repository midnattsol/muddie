//! The plugins of a session: switched on and off, installed in its
//! profile, offered for the MUD connected to, downloaded and removed.

use super::plugin_sync::Installed;
use super::*;
use crate::plugins::{self, Plugin};

impl Tab {
    /// The plugins there are, as last looked for.
    pub fn plugins(&self) -> &[Plugin] {
        &self.plugins
    }

    /// Looks again for the plugins there are: those downloaded may have
    /// changed.
    pub(super) fn find_plugins(&mut self) {
        self.plugins = plugins::all(self.profiles.as_ref());
    }

    /// The plugin of this id or name, if there is one.
    pub(crate) fn plugin(&self, id: &str) -> Option<Plugin> {
        let id = id.trim();
        // By its id, its folder, or the name it is shown by now.
        (self.plugins.iter())
            .find(|plugin| {
                plugin.id == id
                    || plugin.name.eq_ignore_ascii_case(id)
                    || plugin.shown_name().to_lowercase() == id.to_lowercase()
            })
            .cloned()
    }

    /// Whether a plugin is on in this session.
    pub(super) fn plugin_on(&self, plugin: &Plugin) -> bool {
        plugin.is_on(&self.config.plugins_on, &self.config.plugins_off)
    }

    /// Switches a plugin on or off, at once and without running the other
    /// scripts again, and keeps that with the profile if there is one;
    /// without one, it is run as it comes, for the session.
    /// With it, those it needs, or that need it, as [`plugins::switched_with`]
    /// says, each said; refused, said why, if it needs one there is not.
    pub(super) fn set_plugin(&mut self, plugin: &Plugin, on: bool) {
        let all = self.plugins().to_vec();
        let switched = plugins::switched_with(&all, plugin, on, |other| self.plugin_on(other));
        let switched = match switched {
            Ok(switched) => switched,
            Err(why) => {
                return self.refuse(&trf("{0} cannot run: {1}", &[&plugin.shown_name(), &why]));
            }
        };
        for other in switched.iter().filter(|other| other.id != plugin.id) {
            self.set_one_plugin(other, on);
            let said = match on {
                true => trf(
                    "{0} is on too: {1} needs it.",
                    &[&other.shown_name(), &plugin.shown_name()],
                ),
                false => trf(
                    "{0} is off too: it needs {1}.",
                    &[&other.shown_name(), &plugin.shown_name()],
                ),
            };
            self.note(&said);
        }
        self.set_one_plugin(plugin, on);
        // What a MUD sends once, on logging in (where the player is, the
        // gauges whole), it does not send again for a plugin that asks
        // for it later: said once, for all switched on.
        if on && self.is_connected() {
            self.note(&trf(
                "{0} is on. For the MUD to send what it sends on logging in, such as where you are and your gauges, reconnect: {1}.",
                &[&plugin.shown_name(), crate::shortcuts::RECONNECT.written()],
            ));
        }
    }

    /// Switches one plugin on or off, as [`Tab::set_plugin`] does.
    fn set_one_plugin(&mut self, plugin: &Plugin, on: bool) {
        self.config.switch_plugin(plugin, on);
        // Switched off, it is not switched on again by itself on
        // connecting to its MUD.
        self.config.plugins_declined.retain(|id| *id != plugin.id);
        if !on {
            self.config.plugins_declined.push(plugin.id.clone());
        }
        self.run_plugin(plugin, on);
        self.keep_plugins();
    }

    /// Switches on the plugin made for the MUD at `host` before connecting
    /// to it, unless it was switched off or declined in this profile: what
    /// it asks the MUD for has to be asked for from the start. Said, with
    /// how to switch it off.
    pub(super) fn switch_on_plugin_for(&mut self, host: &str) {
        let Some(plugin) = plugins::for_mud(&self.plugins, host, "").cloned() else {
            return;
        };
        if self.plugin_on(&plugin) || self.config.plugins_declined.contains(&plugin.id) {
            return;
        }
        // With what it needs, before it.
        let all = self.plugins().to_vec();
        let Ok(switched) =
            plugins::switched_with(&all, &plugin, true, |other| self.plugin_on(other))
        else {
            return;
        };
        for one in &switched {
            self.config.switch_plugin(one, true);
            self.run_plugin(one, true);
            if one.id != plugin.id {
                self.note(&trf(
                    "{0} is on too: {1} needs it.",
                    &[&one.shown_name(), &plugin.shown_name()],
                ));
            }
        }
        self.keep_plugins();
        self.note(&trf(
            "{0} is on, made for this MUD: {1} It can be switched off in the profile's plugins.",
            &[&plugin.shown_name(), &plugin.about()],
        ));
    }

    /// Starts or stops a plugin in this session: installed in the profile
    /// the first time, and then its folders of scripts and of gauges are
    /// switched on or off.
    pub(super) fn run_plugin(&mut self, plugin: &Plugin, on: bool) {
        if self.plugin_offer.as_ref() == Some(plugin) {
            self.plugin_offer = None;
        }
        // One made for another API is not run: it is said why.
        let fits = match &plugin.unread {
            Some(why) => Err(format!("its plugin.toml cannot be read: {why}")),
            None => crate::plugins::api_fits(plugin.manifest.api),
        };
        if let (true, Err(why)) = (on, fits) {
            return self.refuse(&trf("{0} cannot run: {1}", &[&plugin.shown_name(), &why]));
        }
        // One made here runs from where it is made, as it is: it is never
        // installed among the scripts, where what it leaves would stay.
        if self.own_scripts_dir().is_some() && !plugin.is_own() {
            if on && !self.config.plugins_installed.contains_key(&plugin.id) {
                self.install_plugin_files(plugin, false);
            }
            self.switch_installed(plugin, on);
        } else if on {
            self.run_as_it_comes(plugin);
            self.run_rules();
        } else {
            for (name, _) in &plugin.scripts {
                let owner = as_it_comes(plugin, name);
                self.scripts.unload(&owner);
                // What it showed and played goes with it.
                self.drop_unloaded(&owner);
            }
            self.rules.drop_folder(plugin.folder());
            self.run_rules();
        }
        self.run_actions();
        self.sync_modules();
    }

    /// Installs a plugin in the profile: its scripts in a folder named
    /// after it, its gauges among the profile's. What there is of it
    /// already is kept; installed `again`, what it installed is put back
    /// as it came. What was added is kept either way. Returns whether it
    /// was.
    pub(super) fn install_plugin_files(&mut self, plugin: &Plugin, again: bool) -> bool {
        let Some(folder) = self.own_scripts_dir().map(|dir| dir.join(plugin.folder())) else {
            return false;
        };
        let Some(mut theirs) = self.plugin_rules(plugin) else {
            return false;
        };
        self.clear_before(plugin, &folder, &theirs);
        let written = std::fs::create_dir_all(&folder).and_then(|()| {
            for (name, code) in &plugin.scripts {
                let path = folder.join(name);
                if again || !path.exists() {
                    crate::whole::put(&path, code)?;
                }
            }
            Ok(())
        });
        if let Err(error) = written {
            self.refuse(&trf(
                "{0} could not be installed: {1}",
                &[&plugin.shown_name(), &error.to_string()],
            ));
            return false;
        }
        self.place_gauges(&mut theirs.gauges, again);
        self.change_rules(|rules| rules.bring(&theirs, again));
        // What it is and what it installed: to tell later what was changed
        // since, and what it no longer has.
        let mark = Installed::of(plugin, &folder, &theirs).mark(plugin);
        (self.config.plugins_installed).insert(plugin.id.clone(), mark);
        self.keep_plugins();
        true
    }

    /// What offers something to do with the map: the plugin whose script it
    /// is, by its name, or the script, by its own.
    pub(super) fn offered_by(&self, owner: &str) -> String {
        let path = std::path::Path::new(owner);
        let folder = path.parent().and_then(std::path::Path::file_name);
        let plugin = (self.plugins.iter())
            .find(|plugin| folder.is_some_and(|folder| folder == plugin.folder()));
        match (plugin, path.file_stem()) {
            (Some(plugin), _) => plugin.shown_name(),
            (None, Some(stem)) => stem.to_string_lossy().into_owned(),
            (None, None) => owner.to_owned(),
        }
    }

    /// What a plugin brings to the rules, in a folder of its name, as its
    /// scripts are, to be switched with them; none, and said, if its rules
    /// cannot be read.
    fn plugin_rules(&mut self, plugin: &Plugin) -> Option<crate::rules::Rules> {
        match plugin.read_rules() {
            Ok(mut theirs) => {
                theirs.put_in(plugin.folder());
                Some(theirs)
            }
            Err(error) => {
                self.refuse(&trf(
                    "The rules of {0} could not be read: {1}",
                    &[&plugin.shown_name(), &error],
                ));
                None
            }
        }
    }

    /// Installs a plugin again, putting back what it installed as it came,
    /// and runs its scripts again.
    pub fn install_plugin_again(&mut self, plugin: &Plugin) {
        if !self.install_plugin_files(plugin, true) {
            return;
        }
        if let Some(folder) = self.own_scripts_dir().map(|dir| dir.join(plugin.folder())) {
            for (name, _) in &plugin.scripts {
                let path = folder.join(name);
                if self.scripts.is_loaded(&path) {
                    self.run_script(&path);
                }
            }
        }
        // Those it has anew, too.
        self.scripts_synced = None;
        self.sync_scripts();
        self.run_actions();
        self.note(&trf("{0} installed again.", &[&plugin.shown_name()]));
    }

    /// Runs a plugin as it comes, in a session with no profile to install
    /// it in: its scripts as they are, its gauges among the session's
    /// rules, unsaved.
    pub(super) fn run_as_it_comes(&mut self, plugin: &Plugin) {
        // Each may ask for another as a module.
        for (name, code) in &plugin.scripts {
            let owner = as_it_comes(plugin, name);
            self.scripts.unload(&owner);
            self.drop_unloaded(&owner);
            self.scripts.offer_module(&owner, code);
        }
        let run = (plugin.scripts.iter())
            .filter(|(name, _)| !crate::profile::is_module(std::path::Path::new(name)));
        for (name, code) in run {
            let owner = as_it_comes(plugin, name);
            let place = owner.trim_end_matches(".luau");
            self.scripts
                .know_place(&owner, place, Some(plugin.folder()));
            self.scripts.exec_owned(&owner, &owner, code);
        }
        let Some(mut theirs) = self.plugin_rules(plugin) else {
            return;
        };
        self.place_gauges(&mut theirs.gauges, false);
        self.rules.bring(&theirs, false);
    }

    /// Puts the gauges a plugin brings in the panels they name, as they are
    /// installed: those it brings again, or new to the profile.
    fn place_gauges(&mut self, gauges: &mut [crate::rules::Gauge], again: bool) {
        let theirs = |known: &crate::rules::Gauge| {
            gauges
                .iter()
                .any(|gauge| crate::rules::same_gauge(known, gauge))
        };
        let known = |gauge: &crate::rules::Gauge| {
            (self.rules.gauges.iter()).any(|known| crate::rules::same_gauge(known, gauge))
        };
        let placing: Vec<bool> = gauges.iter().map(|gauge| again || !known(gauge)).collect();
        // The panels the profile's own gauges are shown in, not the plugin's.
        // Another plugin's, as the standard one's, which most MUDs leave
        // unseen, take no panel from it.
        let of_a_plugin = |gauge: &crate::rules::Gauge| {
            (self.plugins.iter()).any(|plugin| brought_by(gauge, plugin))
        };
        let mut used: std::collections::HashSet<u32> = (self.rules.gauges.iter())
            .filter(|gauge| !theirs(gauge) && !of_a_plugin(gauge))
            .filter_map(|gauge| self.gauges_panel_of(&gauge.panel))
            .collect();
        for (gauge, placing) in gauges.iter_mut().zip(placing) {
            let name = gauge.panel.trim().to_owned();
            if placing && !name.is_empty() {
                let id = self.gauges_panel_called(&name, |id| used.contains(&id));
                // Taken: the next name is not given it.
                used.insert(id);
            }
        }
    }

    /// Switches the folders of the scripts and the gauges a plugin
    /// installed on or off, as saved: what is switched off in them stays
    /// so.
    fn switch_installed(&mut self, plugin: &Plugin, on: bool) {
        self.change_rules(|rules| rules.set_folder_on_everywhere(plugin.folder(), on));
        self.scripts_synced = None;
        self.sync_scripts();
    }

    /// Changes the rules as saved, and in the editor if it is open, and
    /// puts them to work; if they cannot be saved, nothing changes.
    /// `change` is made to each as it is, so it finds what it changes by
    /// name, not by where it was. Whether they were kept.
    pub(super) fn change_rules(&mut self, change: impl Fn(&mut Rules)) -> bool {
        let mut rules = self.rules.clone();
        change(&mut rules);
        if !self.keep_rules(rules) {
            return false;
        }
        // The rules being edited, in the editor or a gauge's details over
        // the game, so that closing them does not put back what was.
        if self.editor.open || self.editor.drafting {
            change(&mut self.editor.draft);
            change(&mut self.editor.seen);
        }
        true
    }

    /// Saves which plugins are on with the profile, if there is one;
    /// without one they are as set for as long as the session lasts.
    pub(super) fn keep_plugins(&mut self) {
        let (on, off, declined, installed) = (
            self.config.plugins_on.clone(),
            self.config.plugins_off.clone(),
            self.config.plugins_declined.clone(),
            self.config.plugins_installed.clone(),
        );
        self.keep_in_profile(move |profile| {
            profile.plugins_on = on;
            profile.plugins_off = off;
            profile.plugins_declined = declined;
            profile.plugins_installed = installed;
        });
    }

    /// Offers the plugin made for the MUD at `host`, or that gives itself
    /// `name`, unless it is on already or was declined for this profile.
    pub(super) fn offer_plugin_for(&mut self, host: &str, name: &str) {
        let Some(plugin) = plugins::for_mud(&self.plugins, host, name).cloned() else {
            return;
        };
        let declined = self.config.plugins_declined.contains(&plugin.id);
        if self.plugin_on(&plugin) || declined || self.plugin_offer.as_ref() == Some(&plugin) {
            return;
        }
        // Said, and kept under the bell, with a way to it from the
        // keyboard: the palette has it as it has every plugin.
        let said = trf(
            "There is a plugin for {0}: {1} To enable it, open the messages with {2}, or write Plugin {0} in the palette.",
            &[
                &plugin.shown_name(),
                &plugin.about(),
                crate::shortcuts::MESSAGES.written(),
            ],
        );
        self.keep_message(&said, false, false);
        self.voice.say(&said);
        self.plugin_offer = Some(plugin);
    }

    /// The plugin offered for this MUD was declined: it is not offered
    /// again in this profile, and stays in the settings.
    pub(super) fn decline_plugin(&mut self) {
        if let Some(plugin) = self.plugin_offer.take() {
            self.config.plugins_declined.push(plugin.id);
            self.keep_plugins();
        }
    }

    /// What the plugin offered for this MUD is and does, if one is.
    pub fn plugin_offered(&self) -> Option<(String, String)> {
        let plugin = self.plugin_offer.as_ref()?;
        Some((
            trf("There is a plugin for {0}.", &[&plugin.shown_name()]),
            plugin.about(),
        ))
    }

    /// Answers the offer of a plugin: switched on, or not offered again.
    pub fn answer_plugin_offer(&mut self, enable: bool) {
        match (self.plugin_offer.clone(), enable) {
            (Some(plugin), true) => self.set_plugin(&plugin, true),
            (Some(_), false) => self.decline_plugin(),
            (None, _) => {}
        }
    }

    /// The GMCP modules to ask the MUD for now: the client's own, and
    /// those the scripts loaded ask for, the plugins' among them.
    pub(super) fn wanted_modules(&self) -> Vec<String> {
        let mut modules = muddie_core::Config::default().gmcp_supports;
        for module in self.scripts.supports() {
            if !modules.contains(&module) {
                modules.push(module);
            }
        }
        modules
    }

    /// Tells the connection which GMCP modules are wanted, when that
    /// changed: it tells the MUD what was added and what was removed.
    pub(super) fn sync_modules(&mut self) {
        let wanted = self.wanted_modules();
        if wanted == self.supports {
            return;
        }
        if let Some(connection) = &self.connection {
            let _ = (connection.commands).send(Command::GmcpSupports(wanted.clone()));
        }
        self.supports = wanted;
    }

    /// Removes a plugin from this profile: what it installed goes, its
    /// scripts and its gauges, and one downloaded is deleted too once no
    /// profile has it installed.
    pub fn remove_plugin(&mut self, name: &str) {
        let Some(plugin) = self.plugin(name).filter(|plugin| plugin.is_git()) else {
            return self.refuse(tr("No such plugin is installed."));
        };
        self.config.switch_plugin(&plugin, false);
        // Only what it installed: a folder of the same name may hold the
        // player's own scripts too.
        if let Some(folder) = self.own_scripts_dir().map(|dir| dir.join(plugin.folder())) {
            self.take_out(&plugin, &folder);
        }
        self.config.plugins_installed.remove(&plugin.id);
        self.keep_plugins();
        self.change_rules(|rules| rules.drop_folder(plugin.folder()));
        let elsewhere = self.profiles.as_ref().is_some_and(|profiles| {
            (profiles.names().iter())
                .filter(|other| Some(other.as_str()) != self.profile.as_deref())
                .filter_map(|other| profiles.load(other).ok())
                .any(|other| other.plugins_installed.contains_key(&plugin.id))
        });
        let download = self
            .profiles
            .as_ref()
            .map(|profiles| profiles.plugins_dir());
        if let (false, Some(download)) = (elsewhere, download) {
            // Downloaded into a folder by its id, which is that folder's
            // name: what it calls itself may be another's.
            if let Err(error) = std::fs::remove_dir_all(download.join(&plugin.id)) {
                return self.refuse(&trf(
                    "The plugin could not be removed: {0}",
                    &[&error.to_string()],
                ));
            }
        }
        self.find_plugins();
        self.load_scripts();
        self.note(&trf("Plugin {0} removed.", &[&plugin.shown_name()]));
    }

    /// Reports downloads and updates of plugins that have ended: one
    /// downloaded is switched on, one updated installed again where it is.
    pub(super) fn check_plugin_jobs(&mut self, ctx: &egui::Context) {
        let mut ended = Vec::new();
        self.plugin_jobs
            .retain(|(job, enable)| match job.try_recv() {
                Ok(outcome) => {
                    ended.push((outcome, *enable));
                    false
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => true,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => false,
            });
        if !self.plugin_jobs.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        for (outcome, downloaded) in ended {
            self.find_plugins();
            let found = outcome.map(|name| (self.plugin(&name), name));
            match found {
                Ok((Some(plugin), _)) if downloaded => {
                    self.note(&trf("Plugin {0} installed.", &[&plugin.shown_name()]));
                    self.set_plugin(&plugin, true);
                }
                Ok((Some(plugin), _)) => {
                    self.note(&trf("Plugin {0} updated.", &[&plugin.shown_name()]));
                    self.git_plugin_updated(&plugin);
                }
                Ok((None, name)) => self.refuse(&trf(
                    "The plugin could not be installed or updated: {0}",
                    &[&name],
                )),
                Err(error) => self.refuse(&trf(
                    "The plugin could not be installed or updated: {0}",
                    &[&error],
                )),
            }
        }
    }

    /// Downloads a plugin from a git repository and switches it on: the
    /// address, then a name for it if the address does not give one.
    pub fn install_plugin(&mut self, argument: &str) {
        let (address, given) = argument.split_once(' ').unwrap_or((argument, ""));
        let name = match given.trim() {
            "" => plugins::git::name_from_address(address),
            given => crate::profile::valid_name(given).then(|| given.to_owned()),
        };
        let folder = self.profiles.as_ref().map(Profiles::plugins_dir);
        match (folder, name) {
            (Some(folder), Some(name)) => {
                self.note(&trf("Installing {0}…", &[&name]));
                self.plugin_jobs
                    .push((plugins::git::download(&folder, &name, address), true));
            }
            (None, _) => self.refuse(tr(
                "Plugins need a configuration folder, and none was found.",
            )),
            (_, None) => self.refuse(tr(
                "Give the plugin a name after the address: letters, digits, - and _.",
            )),
        }
    }

    /// Brings a plugin downloaded up to date, and installs it again where
    /// it is installed.
    pub fn update_plugin(&mut self, name: &str) {
        let Some(plugin) = self.plugin(name).filter(|plugin| plugin.is_git()) else {
            return self.refuse(tr("No such plugin is installed."));
        };
        match self.profiles.as_ref().map(Profiles::plugins_dir) {
            Some(folder) => {
                self.note(&trf("Updating {0}…", &[&plugin.name]));
                self.plugin_jobs
                    .push((plugins::git::update(&folder, &plugin.name), false));
            }
            None => self.refuse(tr(
                "Plugins need a configuration folder, and none was found.",
            )),
        }
    }

    /// Switches a plugin on in this profile, or off.
    pub(super) fn enable_plugin(&mut self, name: &str, enable: bool) {
        let Some(plugin) = self.plugin(name) else {
            return self.refuse(tr("No such plugin is installed."));
        };
        self.set_plugin(&plugin, enable);
        self.note(&if enable {
            trf("Plugin {0} enabled.", &[&plugin.shown_name()])
        } else {
            trf("Plugin {0} disabled.", &[&plugin.shown_name()])
        });
    }
}

/// What a script of a plugin run as it comes is known by.
fn as_it_comes(plugin: &Plugin, script: &str) -> String {
    format!("{}/{script}", plugin.folder())
}

/// Whether a gauge is in the folder of a plugin, or in one inside it.
fn brought_by(gauge: &crate::rules::Gauge, plugin: &Plugin) -> bool {
    gauge.folder.split('/').next() == Some(plugin.folder())
}
