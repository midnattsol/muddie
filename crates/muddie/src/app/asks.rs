//! What is asked before something is done: the name for a new profile, a
//! copy or another name, whether to delete one, where to install a plugin
//! from, and whether to remove one.

use super::*;
use crate::profile::Profile;
use crate::templates::Template;

/// A question asked before something is done, with what was typed so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Ask {
    /// Read the templates once when the dialog opens. Create the profile
    /// from the same template the user saw, even if its file changes.
    New {
        name: String,
        game: Option<usize>,
        templates: (Vec<Template>, Vec<String>),
    },
    /// The name to keep the session on screen under.
    SaveSession(String),
    Rename {
        from: String,
        to: String,
    },
    Duplicate {
        from: String,
        to: String,
    },
    Delete(String),
    /// The address of the git repository of a plugin to install, in the
    /// profile of this name, or the session's with none.
    Install {
        address: String,
        profile: Option<String>,
    },
    /// Whether to remove a plugin downloaded from a profile.
    RemovePlugin {
        name: String,
        profile: Option<String>,
    },
}

impl Ask {
    fn title(&self) -> &'static str {
        match self {
            Ask::New { .. } => tr("New profile"),
            Ask::SaveSession(_) => tr("Save as profile"),
            Ask::Rename { .. } => tr("Rename profile"),
            Ask::Duplicate { .. } => tr("Duplicate profile"),
            Ask::Delete(_) => tr("Delete profile"),
            Ask::Install { .. } => tr("Install a plugin"),
            Ask::RemovePlugin { .. } => tr("Remove plugin"),
        }
    }

    /// What doing it is called, on its button.
    fn verb(&self) -> &'static str {
        match self {
            Ask::New { .. } => tr("Create"),
            Ask::SaveSession(_) => tr("Save"),
            Ask::Rename { .. } => tr("Rename"),
            Ask::Duplicate { .. } => tr("Duplicate"),
            Ask::Delete(_) => tr("Delete"),
            Ask::Install { .. } => tr("Install"),
            Ask::RemovePlugin { .. } => tr("Remove"),
        }
    }

    /// What is being typed, for those that ask for something, with what
    /// it is called and an example of it.
    fn typed_mut(&mut self) -> Option<(&mut String, &'static str, &'static str)> {
        match self {
            Ask::New { name, .. } | Ask::SaveSession(name) => Some((name, tr("Name"), "")),
            Ask::Rename { to, .. } | Ask::Duplicate { to, .. } => Some((to, tr("Name"), "")),
            Ask::Install { address, .. } => Some((
                address,
                tr("Address of its git repository"),
                "https://github.com/…/….git",
            )),
            Ask::Delete(_) | Ask::RemovePlugin { .. } => None,
        }
    }
}

impl App {
    /// Does what was chosen in a profile's menu, asking first what has
    /// to be asked.
    pub(super) fn profile_action(&mut self, action: ProfileAction, name: &str) {
        let Some(profiles) = &self.profiles else {
            return;
        };
        let from = name.to_owned();
        self.asking = match action {
            ProfileAction::Edit => return self.edit_profile(name),
            ProfileAction::Duplicate => Some(Ask::Duplicate {
                to: profiles.unused_name(name),
                from,
            }),
            ProfileAction::Rename => Some(Ask::Rename {
                to: from.clone(),
                from,
            }),
            ProfileAction::Delete => Some(Ask::Delete(from)),
        };
        self.ask_error = None;
    }

    /// Asks for a name to keep the session on screen under.
    pub(super) fn ask_save_session(&mut self) {
        let Some(profiles) = &self.profiles else {
            return;
        };
        let suggested = self.tabs[self.active].suggested_profile_name();
        self.asking = Some(Ask::SaveSession(profiles.unused_name(&suggested)));
        self.ask_error = None;
    }

    /// The question being asked, if any, over the window.
    pub(super) fn ask_window(&mut self, ctx: &egui::Context) {
        // The keyboard is put in it once, as it opens; after that, Tab
        // goes where it is pressed to.
        let placed = egui::Id::unique("question keyboard placed");
        let Some(mut ask) = self.asking.take() else {
            ctx.data_mut(|data| data.remove_temp::<bool>(placed));
            return;
        };
        let place = !ctx.data(|data| data.get_temp::<bool>(placed).unwrap_or(false));
        ctx.data_mut(|data| data.insert_temp(placed, true));
        let in_use = match &ask {
            Ask::Delete(name) => self.tabs.iter().any(|tab| tab.uses_profile(name)),
            _ => false,
        };
        let mut open = true;
        let profiles = self.profiles.clone();
        let unused = |name: &str| {
            (profiles.as_ref())
                .map_or_else(|| name.to_owned(), |profiles| profiles.unused_name(name))
        };
        widgets::scrollable_dialog(
            ctx,
            "profile question",
            ask.title(),
            &mut open,
            size::DIALOG_S,
            |ui| {
                ui.spacing_mut().item_spacing.y = size::GAP_S;
                let answer = ask_body(
                    ui,
                    &mut ask,
                    place,
                    in_use,
                    self.ask_error.as_deref(),
                    &unused,
                );
                if let Some(confirmed) = answer {
                    if confirmed {
                        self.answer(&ask);
                    }
                    if !confirmed || self.ask_error.is_none() {
                        ui.close();
                    }
                }
            },
        );
        self.asking = open.then_some(ask);
    }

    /// Does what was asked, once answered; a name that cannot be taken
    /// is said in the question, which stays.
    fn answer(&mut self, ask: &Ask) {
        let Some(profiles) = self.profiles.clone() else {
            return;
        };
        if matches!(
            ask,
            Ask::New { .. } | Ask::SaveSession(_) | Ask::Rename { .. } | Ask::Duplicate { .. }
        ) && let Err(error) = self.keep_chosen_profile()
        {
            self.ask_error = Some(error);
            return;
        }
        let done = match ask {
            Ask::New {
                name,
                game,
                templates,
            } => {
                let template = game.and_then(|index| templates.0.get(index));
                Self::create_profile(&profiles, name, template)
            }
            Ask::SaveSession(name) => self.save_session_as(&profiles, name),
            Ask::Rename { from, to } => self.rename_profile(&profiles, from, to),
            Ask::Duplicate { from, to } => profiles
                .duplicate(from, to.trim())
                .map(|()| Some(to.trim().to_owned())),
            Ask::Delete(name) => self.delete_profile(&profiles, name),
            Ask::Install { address, profile } => {
                self.session_of(profile.as_deref())
                    .install_plugin(address.trim());
                Ok(None)
            }
            Ask::RemovePlugin { name, profile } => {
                self.session_of(profile.as_deref()).remove_plugin(name);
                Ok(None)
            }
        };
        match done {
            Ok(edit) => {
                self.ask_error = None;
                self.tabs.iter_mut().for_each(Tab::profiles_changed);
                if let Some(name) = edit {
                    self.edit_profile(&name);
                    // Made now, it is filled in next, from where it connects.
                    if matches!(ask, Ask::New { .. }) {
                        self.profile_tab = ProfileTab::Connection;
                        self.host_wanted = true;
                    }
                }
            }
            Err(error) => self.ask_error = Some(error),
        }
    }

    /// Makes a profile, empty to be filled in, or for a game: with where
    /// it is played and its plugin on, which is installed when the profile
    /// is first played with. Returns its name.
    fn create_profile(
        profiles: &Profiles,
        name: &str,
        game: Option<&Template>,
    ) -> Result<Option<String>, String> {
        let name = name.trim();
        profiles.free_name(name)?;
        let mut profile = Profile::default();
        if let Some(template) = game {
            template.fill(&mut profile);
        }
        profiles.save(name, &profile)?;
        Ok(Some(name.to_owned()))
    }

    /// Keeps the session on screen as a profile. Returns its name.
    fn save_session_as(
        &mut self,
        profiles: &Profiles,
        name: &str,
    ) -> Result<Option<String>, String> {
        let name = name.trim();
        profiles.free_name(name)?;
        self.tabs[self.active].save_as_profile(name)?;
        Ok(Some(name.to_owned()))
    }

    /// Gives a profile another name; the sessions playing with it go on
    /// with it under that one.
    fn rename_profile(
        &mut self,
        profiles: &Profiles,
        from: &str,
        to: &str,
    ) -> Result<Option<String>, String> {
        let to = to.trim();
        if to == from {
            return Ok(None);
        }
        profiles.rename(from, to)?;
        let sessions = self.tabs.iter_mut().chain(self.profile_session.as_mut());
        for tab in sessions.filter(|tab| tab.uses_profile(from)) {
            tab.profile_renamed(to);
        }
        if let Some(edit) = self.editing.as_mut().filter(|edit| edit.name == from) {
            edit.name = to.to_owned();
        }
        if let Some(open) = self.settings.window.open_folders.remove(from) {
            self.settings
                .window
                .open_folders
                .insert(to.to_owned(), open);
            self.settings_unsaved = true;
        }
        Ok(None)
    }

    /// Deletes a profile no session plays with.
    fn delete_profile(
        &mut self,
        profiles: &Profiles,
        name: &str,
    ) -> Result<Option<String>, String> {
        profiles.delete(name)?;
        if self
            .profile_session
            .as_ref()
            .is_some_and(|tab| tab.uses_profile(name))
        {
            self.profile_session = None;
        }
        if self.settings.window.open_folders.remove(name).is_some() {
            self.settings_unsaved = true;
        }
        // The window goes on with another, if there is one.
        if self.editing.as_ref().is_some_and(|edit| edit.name == name) {
            self.editing = None;
            if self.show_profiles {
                self.open_profiles(None);
            }
        }
        Ok(None)
    }
}

/// The game a new profile is for, chosen from the templates, or another,
/// filled in by hand. Choosing one names the profile after it, unless it
/// was named otherwise already, and says what it brings. Templates that
/// could not be read are said too.
fn choose_game(
    ui: &mut Ui,
    place: bool,
    name: &mut String,
    game: &mut Option<usize>,
    (templates, problems): &(Vec<Template>, Vec<String>),
    unused: &dyn Fn(&str) -> String,
) {
    let label = widgets::field_label(ui, tr("Game"));
    let by_hand = tr("Another, filled in by hand");
    let before = *game;
    let choices: Vec<_> = std::iter::once((None, by_hand.to_owned()))
        .chain(
            templates
                .iter()
                .enumerate()
                .map(|(index, template)| (Some(index), template.name.clone())),
        )
        .collect();
    let chosen = widgets::choose(ui, "new profile game", game, &choices, |_| {
        by_hand.to_owned()
    });
    // The first thing to choose, and what fills in the rest: where the
    // keyboard starts, and said so.
    let about = tr("Choosing a game fills in its address and turns on its plugin.");
    widgets::describe_control(&chosen, tr("Game"), Some(about));
    ui.ctx()
        .accesskit_node_builder(label.id, |node| node.set_hidden());
    if place {
        chosen.request_focus();
    }
    if *game != before {
        // Named after the game, unless named otherwise already.
        let default = |index: Option<usize>| {
            unused(index.map_or(tr("New profile"), |index| templates[index].name.as_str()))
        };
        if *name == default(before) || name.trim().is_empty() {
            *name = default(*game);
        }
    }
    if let Some(index) = *game {
        widgets::page_note(
            ui,
            &trf(
                "Ready to play {0}: its address, and its plugins, which install what they bring the first time you connect.",
                &[&templates[index].name],
            ),
        );
    }
    for problem in problems {
        widgets::problem_note(ui, &trf("A template could not be read: {0}", &[problem]));
    }
    ui.add_space(size::GAP_S);
}

/// What is asked: what to type, under what it is called, or what is
/// about to happen; then Cancel and the button that does it, which stays
/// greyed out until there is something to do it with. Returns true when
/// it is to be done, false when cancelled.
fn ask_body(
    ui: &mut Ui,
    ask: &mut Ask,
    place: bool,
    in_use: bool,
    error: Option<&str>,
    unused: &dyn Fn(&str) -> String,
) -> Option<bool> {
    let verb = ask.verb();
    let new = matches!(ask, Ask::New { .. });
    if let Ask::New {
        name,
        game,
        templates,
    } = ask
    {
        choose_game(ui, place, name, game, templates, unused);
    }
    let mut ready = true;
    let mut entered = false;
    match ask {
        Ask::Delete(name) if in_use => {
            ui.label(trf(
                "{0} is in use by an open session: close it first.",
                &[name],
            ));
            ready = false;
        }
        Ask::Delete(name) => {
            ui.label(trf(
                "Delete {0}? Its scripts, rules, map and layout go with it.",
                &[name],
            ));
        }
        Ask::RemovePlugin { name, .. } => {
            ui.label(trf(
                "Remove {0}? Its scripts and gauges go from this profile, and what was downloaded of it once no profile has it.",
                &[name],
            ));
        }
        _ => {
            if let Some((typed, label, example)) = ask.typed_mut() {
                let field = widgets::field(ui, label, typed, example);
                if place && !new {
                    field.request_focus();
                }
                ready = !typed.trim().is_empty();
                entered =
                    field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            }
        }
    }
    if matches!(ask, Ask::Install { .. }) {
        widgets::page_note(
            ui,
            tr("Only install what you trust: a plugin can send commands as you."),
        );
    }
    if let Some(error) = error {
        widgets::problem_note(ui, error);
    }
    ui.add_space(size::GAP_M);
    let mut answer = None;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
        if ui
            .add_enabled_ui(ready, |ui| widgets::primary_button(ui, verb))
            .inner
            .clicked()
        {
            answer = Some(true);
        }
        if widgets::button(ui, tr("Cancel")).clicked() {
            answer = Some(false);
        }
    });
    if ready && entered {
        answer = Some(true);
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editing(what: &str) -> (egui_kittest::Harness<'static, App>, Profiles) {
        let dir = std::env::temp_dir().join(format!("muddie-{what}-{}", std::process::id()));
        let profiles = Profiles::at(dir);
        profiles.save("First", &Profile::default()).unwrap();
        let mut harness = test_app(Some(profiles.clone()));
        let app = harness.state_mut();
        app.edit_profile("First");
        let edit = app.editing.as_mut().unwrap();
        edit.draft.character = "Naylhena".into();
        edit.password = "example".into();
        (harness, profiles)
    }

    #[test]
    fn renaming_keeps_pending_edits_under_the_new_name_only() {
        let (mut harness, profiles) = editing("rename-pending");
        let app = harness.state_mut();
        app.session_of(Some("First"));
        let folders = vec![(crate::rules::Kind::Trigger, "Chat".to_owned())];
        app.settings
            .window
            .open_folders
            .insert("First".into(), folders.clone());
        app.answer(&Ask::Rename {
            from: "First".into(),
            to: "Second".into(),
        });
        harness.run_steps(3);
        let app = harness.state();
        assert_eq!(profiles.names(), ["Second"]);
        assert_eq!(profiles.load("Second").unwrap().character, "Naylhena");
        assert_eq!(crate::secrets::password("First").unwrap(), None);
        assert_eq!(
            crate::secrets::password("Second").unwrap().as_deref(),
            Some("example")
        );
        assert_eq!(
            app.settings.window.open_folders.get("Second"),
            Some(&folders)
        );
        assert!(!app.settings.window.open_folders.contains_key("First"));
        assert!(app.profile_session.as_ref().unwrap().uses_profile("Second"));
        drop(harness);
        std::fs::remove_dir_all(profiles.folder()).unwrap();
    }

    #[test]
    fn a_copy_includes_what_was_just_typed() {
        let (mut harness, profiles) = editing("duplicate-pending");
        harness.state_mut().answer(&Ask::Duplicate {
            from: "First".into(),
            to: "Copy".into(),
        });
        for name in ["First", "Copy"] {
            assert_eq!(profiles.load(name).unwrap().character, "Naylhena");
            assert_eq!(
                crate::secrets::password(name).unwrap().as_deref(),
                Some("example")
            );
        }
        std::fs::remove_dir_all(profiles.folder()).unwrap();
    }

    #[test]
    fn exiting_keeps_a_profile_even_before_typing_settles() {
        let (mut harness, profiles) = editing("exit-pending");
        eframe::App::on_exit(harness.state_mut(), None);
        assert_eq!(profiles.load("First").unwrap().character, "Naylhena");
        assert_eq!(
            crate::secrets::password("First").unwrap().as_deref(),
            Some("example")
        );
        std::fs::remove_dir_all(profiles.folder()).unwrap();
    }
}
