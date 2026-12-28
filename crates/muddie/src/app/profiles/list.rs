//! The saved profiles in a list, at the left of the Profiles window, and
//! making another.

use super::*;

impl App {
    /// The saved profiles, each with its colour, where it leads and
    /// whether a session plays with it; the one chosen lit up. Its menu
    /// opens on a right click. Under them, making another.
    pub(super) fn profiles_list(&mut self, ui: &mut Ui, listed: &[(String, String)]) {
        let chosen = self.editing.as_ref().map(|edit| edit.name.clone());
        let mut asked = None;
        let room = ui.available_height() - size::CONTROL - size::GAP_M;
        egui::ScrollArea::vertical()
            .id_salt("profiles list")
            .max_height(room)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                widgets::keep_clear_of_bar(ui);
                ui.spacing_mut().item_spacing.y = widgets::LINE_GAP;
                for (name, place) in listed {
                    let in_use = self.tabs.iter().any(|tab| tab.uses_profile(name));
                    let selected = chosen.as_deref() == Some(name.as_str());
                    let row = widgets::profile_row(ui, selected, name, place, in_use);
                    if row.clicked() {
                        asked = Some((ProfileAction::Edit, name.clone()));
                    }
                    crate::widgets::context_menu_of(&row, |ui| {
                        if let Some(action) = profile_menu(ui) {
                            asked = Some((action, name.clone()));
                        }
                    });
                }
                widgets::reveal_focus(ui);
            });
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            self.new_profile_button(ui);
        });
        if let Some((action, name)) = asked {
            self.profile_action(action, &name);
        }
    }

    /// The same choice in one column, with the menu at the top of the page.
    pub(super) fn profile_picker(&mut self, ui: &mut Ui, listed: &[(String, String)]) {
        let current = self
            .editing
            .as_ref()
            .map(|edit| edit.name.clone())
            .unwrap_or_default();
        let picker = widgets::dropdown("profile picker")
            .width(ui.available_width())
            .truncate()
            .selected_text(&current)
            .show_ui(ui, |ui| {
                for (name, _) in listed {
                    if widgets::choice(ui, current == *name, name).clicked() {
                        self.edit_profile(name);
                        ui.close();
                    }
                }
            });
        widgets::describe_control(&picker.response, tr("Profiles"), None);
        widgets::name_tip(picker.response, &current);
    }

    pub(super) fn new_profile_button(&mut self, ui: &mut Ui) {
        if widgets::button(ui, tr("New profile")).clicked() {
            self.carry_out(crate::tab::AppRequest::NewProfile, ui.ctx());
        }
    }
}
