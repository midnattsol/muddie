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
                let mut number = setting.value.as_f64().unwrap_or(least);
                let steps = (0..=200)
                    .map(|at| least + step * f64::from(at))
                    .take_while(|step| *step <= most + f64::EPSILON);
                let choices: Vec<(f64, String)> = steps.map(|step| (step, shown(step))).collect();
                let row = widgets::setting_row(ui, &setting.label, about, &mut |ui| {
                    widgets::choose(ui, &id, &mut number, &choices, shown)
                });
                row.changed().then(|| serde_json::json!(number))
            }
            _ => {
                let mut text = setting.value.as_str().unwrap_or_default().to_owned();
                let row = widgets::setting_row(ui, &setting.label, about, &mut |ui| {
                    widgets::field(ui, &setting.label, &mut text, "")
                });
                row.changed().then(|| serde_json::json!(text))
            }
        };
        if let Some(value) = value {
            changed.push((setting.group.clone(), setting.name.clone(), value));
        }
    }
    changed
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
