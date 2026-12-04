//! Messages over the bottom right corner of the window, which move nothing:
//! what the client says, wherever the user is, and what waits for an
//! answer, such as a plugin offered for the MUD or a newer Muddie. What is said is kept under
//! the bell too, and the screen reader is told of it as it is said.

use super::*;

/// How long a message stays: one of something that could not be done,
/// longer.
const SAID_FOR: std::time::Duration = std::time::Duration::from_secs(6);
const PROBLEM_FOR: std::time::Duration = std::time::Duration::from_secs(10);

/// How many messages are shown at once, at most.
const AT_ONCE: usize = 3;

impl App {
    /// The messages of the session on screen.
    pub(super) fn toasts(&mut self, ctx: &egui::Context) {
        let tab = &self.tabs[self.active];
        let (said, _) = tab.messages();
        let fresh: Vec<&crate::tab::Message> = (said.iter())
            .filter(|message| message.corner)
            .filter(|message| {
                let lasts = if message.problem {
                    PROBLEM_FOR
                } else {
                    SAID_FOR
                };
                message.at.elapsed() < lasts
            })
            .collect();
        let fresh: Vec<(String, bool)> = (fresh.iter().rev().take(AT_ONCE).rev())
            .map(|message| (message.text.clone(), message.problem))
            .collect();
        let offered = tab.plugin_offered();
        let upgrade = self.upgrade_offered();
        if fresh.is_empty() && offered.is_none() && upgrade.is_none() {
            return;
        }
        // Gone when its time is up, even with nothing else moving.
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
        let (mut answer, mut upgrading) = (None, None);
        let width =
            380.0_f32.min((ctx.content_rect().width() - 2.0 * theme::tokens::SPACE_XL).max(160.0));
        egui::Area::new(egui::Id::unique("toasts"))
            .order(egui::Order::Foreground)
            // Above the command line and the bar under it, clear of both.
            .anchor(
                egui::Align2::RIGHT_BOTTOM,
                egui::vec2(-theme::tokens::SPACE_XL, -104.0),
            )
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = size::GAP_S;
                for (text, problem) in &fresh {
                    widgets::toast(ui, text, *problem, None);
                }
                if let Some((what, about)) = &upgrade {
                    upgrading = widgets::offer(ui, (what, about), tr("Bring up to date"), false).0;
                }
                if let Some((what, about)) = &offered {
                    answer = widgets::offer(ui, (what, about), tr("Enable"), false).0;
                }
            });
        if let Some(enable) = answer {
            self.tabs[self.active].answer_plugin_offer(enable);
        }
        if let Some(yes) = upgrading {
            self.answer_upgrade(yes);
        }
    }
}
