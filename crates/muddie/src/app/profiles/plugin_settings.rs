//! What a plugin lets the player choose, under the plugin in the Profiles
//! window: each setting it declared, with the control its kind takes.

use super::*;
use muddie_script::SettingShown;

/// A setting changed: whose, which, and what to.
pub(in crate::app) type Changed = (String, String, serde_json::Value);

/// The rows of the settings of a plugin, as they are: what was changed.
pub(in crate::app) fn setting_rows(ui: &mut Ui, settings: &[&SettingShown]) -> Vec<Changed> {
    let mut changed = Vec::new();
    for setting in settings {
        let about = (!setting.about.is_empty()).then_some(setting.about.as_str());
        let id = format!("{}.{}", setting.group, setting.name);
        let value = match setting.kind.as_str() {
            "switch" => {
                let mut on = setting.value.as_bool().unwrap_or(false);
                let row = widgets::switch_setting(ui, &mut on, &setting.label, about);
                row.changed().then(|| serde_json::json!(on))
            }
            "choice" => {
                let mut chosen = setting.value.as_str().unwrap_or_default().to_owned();
                let row = widgets::setting_row(ui, &setting.label, about, &mut |ui| {
                    widgets::choose(ui, &id, &mut chosen, &setting.choices, |other| other)
                });
                row.changed().then(|| serde_json::json!(chosen))
            }
            "number" => {
                let (least, most, step) = setting.range.unwrap_or((0.0, 100.0, 1.0));
                let count = ((most - least) / step + 1e-9).floor() as usize + 1;
                let number = setting.value.as_f64().unwrap_or(least);
                match count <= 101 {
                    // Each step to choose; each as the step it is, not as
                    // adding up a step at a time would leave it.
                    true => {
                        let at = |index: usize| ((least + step * index as f64) * 1e9).round() / 1e9;
                        let choices: Vec<(f64, String)> = (0..count)
                            .map(|index| (at(index), shown(at(index))))
                            .collect();
                        let mut chosen = (choices.iter())
                            .map(|(step, _)| *step)
                            .min_by(|one, other| {
                                (one - number).abs().total_cmp(&(other - number).abs())
                            })
                            .unwrap_or(number);
                        let row = widgets::setting_row(ui, &setting.label, about, &mut |ui| {
                            widgets::choose(ui, &id, &mut chosen, &choices, shown)
                        });
                        row.changed().then(|| serde_json::json!(chosen))
                    }
                    // Too many to list: typed, and taken on leaving it.
                    false => typed(ui, &id, &setting.label, about, &shown(number))
                        .and_then(|text| text.trim().replace(',', ".").parse::<f64>().ok())
                        .map(|number| serde_json::json!(number)),
                }
            }
            "secret" => secret(
                ui,
                &id,
                &setting.label,
                about,
                setting.value.as_bool() == Some(true),
            ),
            _ => {
                let text = setting.value.as_str().unwrap_or_default();
                typed(ui, &id, &setting.label, about, text).map(|text| serde_json::json!(text))
            }
        };
        if let Some(value) = value {
            changed.push((setting.group.clone(), setting.name.clone(), value));
        }
    }
    changed
}

/// A field of a row, typed into and taken on leaving it, not at each key:
/// what was typed, then. What is being typed is kept between frames.
fn typed(ui: &mut Ui, id: &str, label: &str, about: Option<&str>, now: &str) -> Option<String> {
    let kept = ui.make_persistent_id(("plugin setting typed", id));
    let mut text = ui
        .data(|data| data.get_temp::<String>(kept))
        .unwrap_or_else(|| now.to_owned());
    let (mut left, mut typing) = (false, false);
    widgets::setting_row(ui, label, about, &mut |ui| {
        let field = widgets::row_field(ui, &mut text, "", 200.0);
        (left, typing) = (field.lost_focus(), field.has_focus());
        field
    });
    // Kept only while it is being typed: else it shows what it is.
    match (left, typing) {
        (true, _) => {
            ui.data_mut(|data| data.remove::<String>(kept));
            (text != now).then_some(text)
        }
        (false, true) => {
            ui.data_mut(|data| data.insert_temp(kept, text));
            None
        }
        (false, false) => {
            ui.data_mut(|data| data.remove::<String>(kept));
            None
        }
    }
}

/// A secret's row: a field whose characters are hidden, never showing it,
/// taken on leaving it with something typed; and, while it is set, a
/// button to forget it. Null to forget it, or what was typed.
fn secret(
    ui: &mut Ui,
    id: &str,
    label: &str,
    about: Option<&str>,
    set: bool,
) -> Option<serde_json::Value> {
    let kept = ui.make_persistent_id(("plugin secret typed", id));
    let mut text = ui
        .data(|data| data.get_temp::<String>(kept))
        .unwrap_or_default();
    let (mut left, mut forget) = (false, false);
    let hint = match set {
        true => tr("Set: type to change it"),
        false => tr("Not set"),
    };
    widgets::setting_row(ui, label, about, &mut |ui| {
        if set {
            forget = widgets::button(ui, tr("Forget")).clicked();
            ui.add_space(size::GAP_S);
        }
        let field = widgets::secret_field(ui, &mut text, hint, 200.0);
        left = field.lost_focus();
        field
    });
    if forget {
        ui.data_mut(|data| data.remove::<String>(kept));
        return Some(serde_json::Value::Null);
    }
    match left {
        true => {
            ui.data_mut(|data| data.remove::<String>(kept));
            (!text.is_empty()).then(|| serde_json::json!(text))
        }
        false => {
            ui.data_mut(|data| data.insert_temp(kept, text));
            None
        }
    }
}

/// A number as it is read: with no decimals when it has none.
fn shown(number: f64) -> String {
    match number.fract() == 0.0 {
        true => format!("{number:.0}"),
        false => number.to_string(),
    }
}

impl App {
    /// Changes what a plugin lets choose in every session of `profile`, as
    /// each keeps it: what is wrong is said.
    pub(in crate::app) fn change_plugin_settings(&mut self, profile: &str, changed: Vec<Changed>) {
        for (group, name, value) in changed {
            if let Err(why) = self.change_plugin_setting(profile, &group, &name, value) {
                self.tabs[self.active].say_again(&why, true);
            }
        }
    }

    /// What the scripts of a session set of their plugins' settings, each
    /// other session of its profile takes: one setting, the same in all.
    pub(crate) fn share_settings_set(&mut self) {
        let mut set = Vec::new();
        let sessions = self.tabs.iter_mut().chain(self.profile_session.as_mut());
        for (at, tab) in sessions.enumerate() {
            let changed = tab.take_settings_set();
            if let (Some(profile), false) = (tab.profile_name(), changed.is_empty()) {
                set.push((at, profile.to_owned(), changed));
            }
        }
        for (from, profile, changed) in set {
            let sessions = self.tabs.iter_mut().chain(self.profile_session.as_mut());
            for (at, tab) in sessions.enumerate() {
                if at == from || !tab.uses_profile(&profile) {
                    continue;
                }
                for (group, name, value) in &changed {
                    // One that does not run that plugin has nothing to take.
                    let _ = tab.change_plugin_setting(group, name, value.clone());
                }
            }
        }
    }

    /// Changes one setting a plugin declared, in every session of
    /// `profile`, as the player or an AI chooses: the one way it is done.
    pub(crate) fn change_plugin_setting(
        &mut self,
        profile: &str,
        group: &str,
        name: &str,
        value: serde_json::Value,
    ) -> Result<(), String> {
        let sessions = self.tabs.iter_mut().chain(self.profile_session.as_mut());
        let mut result = Ok(());
        for tab in sessions.filter(|tab| tab.uses_profile(profile)) {
            if let Err(why) = tab.change_plugin_setting(group, name, value.clone()) {
                result = Err(why);
            }
        }
        result
    }
}
