//! Two pages of the settings: what an AI may do with Muddie, how to let
//! one in and what it did; and how Muddie is brought up to date.

use super::*;

impl App {
    /// What an AI may do, how its application is told of Muddie, and what
    /// it asked.
    pub(super) fn ai_settings(&mut self, ui: &mut Ui) {
        let settings = &mut self.settings;
        widgets::group(ui, |ui| {
            widgets::switch_setting(
                ui,
                &mut settings.ai_setup,
                tr("Let an AI set up Muddie"),
                Some(tr(
                    "An AI can change the settings, keys, rules, scripts and plugins through muddie --mcp, from this computer only. Each change is said.",
                )),
            );
            // Seen while it is off, and why they cannot be changed.
            let first = match settings.ai_setup {
                true => String::new(),
                false => format!(" {}", tr("Let an AI set up Muddie first.")),
            };
            ui.add_enabled_ui(settings.ai_setup, |ui| {
                let about = tr("The AI reads your settings, rules, scripts and plugins, and changes nothing.");
                widgets::switch_setting(
                    ui,
                    &mut settings.ai_only_looks,
                    tr("Only let it look"),
                    Some(&format!("{about}{first}")),
                );
                let about = tr("The AI can make plugins of its own, in plugins/ among the scripts. It never changes the official ones, nor those you installed.");
                widgets::switch_setting(
                    ui,
                    &mut settings.ai_writes_plugins,
                    tr("Let it write plugins"),
                    Some(&format!("{about}{first}")),
                );
            });
        });
        widgets::section(ui, tr("Tell your AI application of Muddie"), |ui| {
            let muddie = std::env::current_exe()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|_| "muddie".to_owned());
            let code = format!("claude mcp add muddie -- \"{muddie}\" --mcp");
            widgets::setting_row(
                ui,
                tr("Copy the command for Claude Code"),
                Some(&code),
                &mut |ui| widgets::copy_button_with(ui, &code),
            );
            let server = serde_json::json!({"mcpServers": {"muddie": {"command": muddie, "args": ["--mcp"]}}});
            let desktop = serde_json::to_string_pretty(&server).unwrap_or_default();
            widgets::setting_row(
                ui,
                tr("Copy the server for Claude Desktop and others"),
                Some(tr(
                    "Muddie among the MCP servers of their settings file, as JSON.",
                )),
                &mut |ui| widgets::copy_button_with(ui, &desktop),
            );
        });
        self.ai_kept(ui);
    }

    /// What an AI asked, written down; and a new key, to leave out whoever
    /// had the old one.
    fn ai_kept(&mut self, ui: &mut Ui) {
        let log = (self.profiles.as_ref()).map(|profiles| profiles.folder().join("ai.log"));
        let mut new_key = false;
        widgets::section(ui, tr("What it did"), |ui| {
            let about = tr(
                "Each thing an AI asked: when, what, and whether it was done. Never what it gave.",
            );
            widgets::setting_row(ui, tr("Open what an AI asked"), Some(about), &mut |ui| {
                let there = log.as_ref().filter(|log| log.is_file());
                let open = ui.add_enabled_ui(there.is_some(), |ui| widgets::button(ui, tr("Open")));
                if let (true, Some(log)) = (open.inner.clicked(), there) {
                    widgets::open_path(log);
                }
                open.inner
            });
            let about = tr(
                "Leaves out whoever had the old one. Your AI application needs nothing: Muddie's helper reads it each time.",
            );
            widgets::setting_row(ui, tr("Change the key"), Some(about), &mut |ui| {
                let change =
                    ui.add_enabled_ui(self.ai.is_some(), |ui| widgets::button(ui, tr("Change")));
                new_key |= change.inner.clicked();
                change.inner
            });
        });
        if new_key {
            // Listening again leaves a new key, and the old one opens nothing.
            self.ai = None;
            self.start_ai();
            if self.ai.is_some() {
                let said = tr("A new key: the old one no longer lets an AI in.");
                self.tabs[self.active].say_again(said, false);
            }
        }
    }

    /// Whether Muddie and its plugins are brought up to date, which this
    /// one is, and a look for a newer one now.
    pub(super) fn updates_settings(&mut self, ui: &mut Ui) {
        let settings = &mut self.settings;
        widgets::group(ui, |ui| {
            widgets::switch_setting(
                ui,
                &mut settings.update_muddie,
                tr("Look for new versions of Muddie"),
                Some(tr(
                    "Muddie looks for a newer version each time it starts, and asks before bringing itself up to date when you leave.",
                )),
            );
            widgets::switch_setting(
                ui,
                &mut settings.update_plugins,
                tr("Update plugins automatically"),
                Some(tr(
                    "Muddie looks for newer official plugins each time it starts.",
                )),
            );
        });
        let installed = self.upgrades.installed.is_some();
        let version = trf("This is Muddie {0}.", &[crate::plugins::version::CURRENT]);
        let about = match installed {
            true => version,
            false => format!(
                "{version} {}",
                tr("It was not installed from a release, so it is not brought up to date.")
            ),
        };
        let mut look = false;
        widgets::group(ui, |ui| {
            widgets::setting_row(
                ui,
                tr("Look for a new version now"),
                Some(&about),
                &mut |ui| {
                    let button = ui
                        .add_enabled_ui(installed && !self.upgrades.is_looking(), |ui| {
                            widgets::button(ui, tr("Look now"))
                        });
                    look |= button.inner.clicked();
                    button.inner
                },
            );
        });
        if look {
            self.upgrades.look_now(ui.ctx());
        }
    }
}
