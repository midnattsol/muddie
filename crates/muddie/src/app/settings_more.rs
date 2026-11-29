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
        widgets::section(ui, tr("Tell your AI application of Muddie"), told_of_muddie);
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

/// The AI applications Muddie knows how to be told of.
#[derive(Clone, Copy, PartialEq)]
enum Application {
    ClaudeCode,
    Codex,
    Opencode,
    ClaudeDesktop,
    Cursor,
    Antigravity,
    Pi,
    Other,
}

/// The application chosen, and what to copy for it: where it goes, and
/// what it is, with the path of this same Muddie.
fn told_of_muddie(ui: &mut Ui) {
    let kept = ui.make_persistent_id("ai application");
    let mut chosen = (ui.data(|data| data.get_temp(kept))).unwrap_or(Application::ClaudeCode);
    let choices: Vec<(Application, String)> = [
        (Application::ClaudeCode, "Claude Code"),
        (Application::Codex, "Codex"),
        (Application::Opencode, "opencode"),
        (Application::ClaudeDesktop, "Claude Desktop"),
        (Application::Cursor, "Cursor"),
        (Application::Antigravity, "Antigravity"),
        (Application::Pi, "Pi"),
    ]
    .into_iter()
    .map(|(application, name)| (application, name.to_owned()))
    .chain([(Application::Other, tr("Another").to_owned())])
    .collect();
    widgets::setting_row(ui, tr("Your AI application"), None, &mut |ui| {
        widgets::choose(ui, "ai application", &mut chosen, &choices, |_| {
            String::new()
        })
    });
    ui.data_mut(|data| data.insert_temp(kept, chosen));
    let muddie = std::env::current_exe()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "muddie".to_owned());
    let (where_, text) = what_it_takes(chosen, &muddie);
    widgets::setting_row(
        ui,
        tr("Copy what it needs"),
        Some(&format!("{where_}\n{text}")),
        &mut |ui| widgets::copy_button_with(ui, &text),
    );
}

/// Where what an application needs goes, and what it is.
fn what_it_takes(application: Application, muddie: &str) -> (&'static str, String) {
    let servers =
        serde_json::json!({"mcpServers": {"muddie": {"command": muddie, "args": ["--mcp"]}}});
    let servers = serde_json::to_string_pretty(&servers).unwrap_or_default();
    match application {
        Application::ClaudeCode => (
            tr("A command, to paste in a terminal."),
            format!("claude mcp add muddie -- \"{muddie}\" --mcp"),
        ),
        Application::Codex => (
            tr("A command, to paste in a terminal."),
            format!("codex mcp add muddie -- \"{muddie}\" --mcp"),
        ),
        Application::Opencode => {
            let config = serde_json::json!({
                "$schema": "https://opencode.ai/config.json",
                "mcp": {"muddie": {"type": "local", "command": [muddie, "--mcp"], "enabled": true}},
            });
            (
                tr(
                    "It goes in opencode.json, in the folder .config/opencode of your home, beside what it has.",
                ),
                serde_json::to_string_pretty(&config).unwrap_or_default(),
            )
        }
        Application::ClaudeDesktop => (
            tr(
                "It goes in claude_desktop_config.json: in Claude Desktop, Settings, Developer, Edit Config.",
            ),
            servers,
        ),
        Application::Cursor => (
            tr("It goes in mcp.json, in the folder .cursor of your home, beside what it has."),
            servers,
        ),
        Application::Antigravity => (
            tr(
                "It goes in mcp_config.json: in the agent's panel, MCP Servers, Manage MCP Servers, View raw config.",
            ),
            servers,
        ),
        Application::Pi => (
            tr(
                "Pi needs an extension for MCP first, such as pi-mcp-adapter; then this goes in mcp.json, in the folder .pi/agent of your home.",
            ),
            servers,
        ),
        Application::Other => (
            tr("Most take this among the MCP servers of their settings file."),
            servers,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each application is told of this Muddie as it takes a server.
    #[test]
    fn each_application_is_told_as_it_takes_a_server() {
        let muddie = "/home/me/.local/bin/muddie";
        let (_, code) = what_it_takes(Application::ClaudeCode, muddie);
        assert_eq!(code, format!("claude mcp add muddie -- \"{muddie}\" --mcp"));
        let (_, code) = what_it_takes(Application::Codex, muddie);
        assert!(code.starts_with("codex mcp add muddie -- "), "{code}");
        let (_, config) = what_it_takes(Application::Opencode, muddie);
        let config: serde_json::Value = serde_json::from_str(&config).unwrap();
        assert_eq!(config["mcp"]["muddie"]["command"][1], "--mcp");
        for application in [
            Application::Cursor,
            Application::Antigravity,
            Application::Pi,
        ] {
            let (_, servers) = what_it_takes(application, muddie);
            let servers: serde_json::Value = serde_json::from_str(&servers).unwrap();
            assert_eq!(servers["mcpServers"]["muddie"]["command"], muddie);
        }
    }
}
