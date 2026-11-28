//! What a plugin lets the player choose, as the player or the AI changes
//! it: in the session, checked by the scripts, and kept.

use super::*;
use muddie_script::SettingShown;

impl Tab {
    /// The settings the plugins and scripts running declared, as they are.
    pub(crate) fn plugin_settings(&self) -> Vec<SettingShown> {
        self.scripts.settings_declared()
    }

    /// Changes a setting a plugin declared: what is wrong if it may not be
    /// so. Its scripts are told, and do what they do of it.
    pub(crate) fn change_plugin_setting(
        &mut self,
        group: &str,
        name: &str,
        value: serde_json::Value,
    ) -> Result<(), String> {
        self.scripts.change_setting(group, name, value)?;
        self.run_actions();
        Ok(())
    }
}
