//! Plugins that need others, put right as the scripts load.

use super::*;
use crate::plugins;

impl Tab {
    /// Each plugin on has what it needs on, as a profile saved before, or
    /// one taken away, may not: switched on, or it off if it cannot be,
    /// each said, before the scripts run.
    pub(super) fn mind_needs(&mut self) {
        let all = self.plugins().to_vec();
        let mut changed = false;
        for plugin in &all {
            if !self.plugin_on(plugin) {
                continue;
            }
            match plugins::switched_with(&all, plugin, true, |other| self.plugin_on(other)) {
                Ok(switched) => {
                    for one in switched.iter().filter(|one| one.id != plugin.id) {
                        one.switch(&mut self.plugins_on, &mut self.plugins_off, true);
                        self.note(&trf(
                            "{0} is on too: {1} needs it.",
                            &[&one.shown_name(), &plugin.shown_name()],
                        ));
                        changed = true;
                    }
                }
                Err(why) => {
                    plugin.switch(&mut self.plugins_on, &mut self.plugins_off, false);
                    self.refuse(&trf("{0} cannot run: {1}", &[&plugin.shown_name(), &why]));
                    changed = true;
                }
            }
        }
        if changed {
            self.keep_plugins();
        }
    }
}
