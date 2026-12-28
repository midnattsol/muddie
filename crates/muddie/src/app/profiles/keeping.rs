//! Keeping a profile as it is changed, and handing it to the sessions that
//! play with it.

use super::*;

/// Whether two profiles differ only in what is typed letter by letter,
/// which is saved once typing stops rather than at every key.
pub(in crate::app) fn only_typed(now: &Profile, before: &Profile) -> bool {
    let mut same = now.clone();
    same.host.clone_from(&before.host);
    same.character.clone_from(&before.character);
    same == *before
}

impl App {
    /// Switches are saved at once. Text waits until typing stops.
    pub(in crate::app) fn keep_profile(&mut self, ctx: &egui::Context) {
        self.reread_profile();
        let Some(edit) = self.editing.as_mut() else {
            return;
        };
        let mut immediate = false;
        if edit.draft != edit.seen {
            immediate = !only_typed(&edit.draft, &edit.seen);
            edit.seen.clone_from(&edit.draft);
            edit.settle.changed();
        }
        if immediate || edit.settle.due(ctx) {
            self.profile_error = self.save_profile_now().err();
        }
    }

    /// Finish both pending writes before changing profiles, copying or
    /// moving their files, connecting, or leaving the application.
    pub(in crate::app) fn keep_chosen_profile(&mut self) -> Result<(), String> {
        self.reread_profile();
        self.save_profile_now()?;
        let Some(edit) = self.editing.as_mut() else {
            return Ok(());
        };
        if !edit.password.is_empty() {
            crate::secrets::set_password(&edit.name, Some(&edit.password)).map_err(|error| {
                trf(
                    "The password could not be saved in the keyring: {0}",
                    &[&error],
                )
            })?;
            edit.password.clear();
        }
        Ok(())
    }

    /// Writes the profile being edited and hands it to its sessions.
    fn save_profile_now(&mut self) -> Result<(), String> {
        let (Some(profiles), Some(edit)) = (&self.profiles, self.editing.as_mut()) else {
            return Ok(());
        };
        edit.settle.clear();
        if edit.draft == edit.saved {
            return Ok(());
        }
        profiles
            .save(&edit.name, &edit.draft)
            .map_err(|error| trf("Could not save the profile: {0}", &[&error]))?;
        edit.saved.clone_from(&edit.draft);
        edit.seen.clone_from(&edit.draft);
        let (name, profile) = (edit.name.clone(), edit.draft.clone());
        self.hand_profile(&name, &profile);
        Ok(())
    }

    /// Hands a profile just saved to the sessions that play with it, the
    /// one way they take it, connected or not: from this window, or from
    /// an AI, which the window then shows, keeping what is being typed in
    /// it and not saved yet.
    pub(in crate::app) fn hand_profile(&mut self, name: &str, profile: &crate::profile::Profile) {
        let sessions = self.tabs.iter_mut().chain(self.profile_session.as_mut());
        for tab in sessions {
            tab.profiles_changed();
            if tab.uses_profile(name) {
                tab.adopt_profile(profile);
            }
        }
        if self
            .editing
            .as_ref()
            .is_some_and(|edit| edit.name == name && edit.saved != *profile)
        {
            self.show_stored(profile.clone());
        }
    }

    /// When a session wrote the profile being edited (a plugin switched
    /// from a command, a channel kept quiet, say), takes all it wrote,
    /// keeping only what is being typed in the window and not saved yet:
    /// what the window saves next is not what was there before.
    pub(in crate::app) fn reread_profile(&mut self) {
        let sessions = self.tabs.iter_mut().chain(self.profile_session.as_mut());
        let written = sessions
            .map(Tab::take_profile_written)
            .fold(false, |any, one| any | one);
        let (Some(profiles), Some(edit), true) = (&self.profiles, self.editing.as_mut(), written)
        else {
            return;
        };
        let Ok(stored) = profiles.load(&edit.name) else {
            return;
        };
        self.show_stored(stored);
    }

    /// The profile being edited, as it is stored now, keeping only what is
    /// being typed and not saved yet.
    fn show_stored(&mut self, stored: crate::profile::Profile) {
        let Some(edit) = self.editing.as_mut() else {
            return;
        };
        let mut draft = stored.clone();
        if edit.draft.host != edit.saved.host {
            draft.host.clone_from(&edit.draft.host);
        }
        if edit.draft.character != edit.saved.character {
            draft.character.clone_from(&edit.draft.character);
        }
        edit.saved = stored;
        edit.seen = draft.clone();
        edit.draft = draft;
    }
}
