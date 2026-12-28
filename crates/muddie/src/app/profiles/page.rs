//! The profile chosen, at the right of the Profiles window: its colour,
//! name, menu and connecting with it, which says when what changed waits
//! for reconnecting; and its parts, each in a tab.

use super::*;

impl App {
    /// The profile chosen, or what to do when there is none.
    pub(in crate::app) fn profile_page(&mut self, ui: &mut Ui, ctx: &egui::Context, compact: bool) {
        let Some(name) = self.editing.as_ref().map(|edit| edit.name.clone()) else {
            return self.no_profile(ui);
        };
        self.profile_heading(ui, ctx, &name, compact);
        let gap = if compact { size::GAP_S } else { size::GAP_M };
        ui.add_space(gap);
        let names = ProfileTab::ALL.map(ProfileTab::name);
        let current = ProfileTab::ALL
            .iter()
            .position(|tab| *tab == self.profile_tab);
        if let Some(chosen) = widgets::segmented(ui, &names, current.unwrap_or(0)) {
            self.profile_tab = ProfileTab::ALL[chosen];
        }
        ui.add_space(gap);
        if compact {
            ui.push_id(&name, |ui| self.profile_contents(ui));
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt(("profile", &name, self.profile_tab))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                widgets::keep_clear_of_bar(ui);
                self.profile_contents(ui);
                widgets::reveal_focus(ui);
            });
    }

    fn profile_contents(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = size::GAP_S;
        self.profile_tab_page(ui);
        if let Some(error) = &self.profile_error {
            widgets::problem_note(ui, error);
        }
        ui.add_space(size::GAP_M);
    }

    /// The tab of the profile on show.
    fn profile_tab_page(&mut self, ui: &mut Ui) {
        if self.profile_tab == ProfileTab::Plugins {
            return self.plugins_groups(ui);
        }
        let Some(edit) = self.editing.as_mut() else {
            return;
        };
        let host_wanted = std::mem::take(&mut self.host_wanted);
        match self.profile_tab {
            ProfileTab::Connection => {
                server_group(ui, &mut edit.draft, host_wanted);
                login_group(ui, edit);
            }
            ProfileTab::Session => {
                let prefs = &mut edit.draft.session;
                keeping_group(ui, prefs);
                logs_group(ui, prefs);
            }
            ProfileTab::Plugins => {}
        }
    }

    /// With no profile yet: what one is, and making the first.
    fn no_profile(&mut self, ui: &mut Ui) {
        if let Some(error) = &self.profile_error {
            widgets::problem_note(ui, error);
            return;
        }
        widgets::page_note(
            ui,
            tr("No profiles yet. A profile keeps a MUD's connection, scripts, map and layout."),
        );
        ui.add_space(size::GAP_M);
        self.new_profile_button(ui);
    }

    /// The profile's colour and name, whether a session plays with it,
    /// and connecting with it and its menu at the right.
    fn profile_heading(&mut self, ui: &mut Ui, ctx: &egui::Context, name: &str, compact: bool) {
        let theme = theme::current();
        let in_use = self.tabs.iter().any(|tab| tab.uses_profile(name));
        let mut asked = None;
        let waits = self.waits_to_reconnect(name);
        // Its name, then connecting and its menu, in the order they are
        // read.
        widgets::right_last(
            ui,
            ui.make_persistent_id(("profile header", name)),
            self,
            |app, ui| {
                if compact {
                    // The picker already names the profile above this row.
                    app.new_profile_button(ui);
                } else {
                    let (tile, _) =
                        ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
                    widgets::initial_tile(ui.painter(), tile, name, theme.surface);
                    ui.add_space(size::GAP_S);
                    let title = RichText::new(name)
                        .font(theme::font(Weight::Semibold, 20.0))
                        .color(theme.text);
                    let shown = ui.add(egui::Label::new(title).selectable(false));
                    widgets::heading_role(ui, &shown, name);
                }
                if in_use {
                    widgets::badge(ui, tr("In use"), true);
                }
                if waits {
                    widgets::badge(ui, tr("Changes pending"), false);
                }
            },
            |app, ui| {
                app.connect_button(ui, ctx, name, waits);
                ui.add_space(size::GAP_S);
                let label = trf("{0} options", &[name]);
                let more = widgets::icon_button(ui, widgets::Icon::More, &label, false);
                crate::widgets::menu_of(&more).show(|ui| asked = profile_menu(ui));
            },
        );
        // Said where it is read, not only over the button.
        if waits {
            widgets::page_note(ui, tr("The changes take effect on reconnecting."));
        }
        if let Some(action) = asked {
            self.profile_action(action, name);
        }
    }

    /// Connects with this profile: in the session on screen if it is not
    /// connected, or else in a new one.
    /// With the session on screen connected with this profile otherwise
    /// than it now says, what changed takes effect on reconnecting: it says
    /// so in its place, and connecting is reconnecting.
    fn connect_button(&mut self, ui: &mut Ui, ctx: &egui::Context, name: &str, reconnect: bool) {
        let label = if reconnect {
            tr("Reconnect")
        } else {
            tr("Connect")
        };
        if !widgets::primary_button(ui, label).clicked() {
            return;
        }
        if let Err(error) = self.keep_chosen_profile() {
            self.profile_error = Some(error);
            return;
        }
        if reconnect {
            self.tabs[self.active].reconnect(ctx);
        } else {
            self.play(name, ctx);
        }
        self.show_profiles = false;
    }

    /// Whether the session on screen plays with this profile as it was,
    /// so that what changed waits for reconnecting.
    fn waits_to_reconnect(&self, name: &str) -> bool {
        let tab = &self.tabs[self.active];
        tab.uses_profile(name) && tab.connection_outdated()
    }
}
