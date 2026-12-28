//! Panels of gauges, and changing a gauge where it is shown.

use super::*;
use crate::panels;

impl Tab {
    /// The panel of gauges called `name`, for gauges that name it, as a
    /// plugin's, which cannot know the panels' ids: one of that name; else
    /// one no gauge is shown in, as the one a profile comes with, called
    /// so; else a new one. `used` says whether a panel has gauges in it.
    pub(in crate::tab) fn gauges_panel_called(
        &mut self,
        name: &str,
        used: impl Fn(u32) -> bool,
    ) -> u32 {
        let name = name.trim();
        let of_gauges = |panel: &&mut PanelSpec| panel.kind == Kind::Gauges;
        let panels = &mut self.layout.panels;
        if let Some(panel) = (panels.iter_mut())
            .filter(of_gauges)
            .find(|panel| panel.name.eq_ignore_ascii_case(name))
        {
            return panel.id;
        }
        if let Some(panel) = (panels.iter_mut())
            .filter(of_gauges)
            .find(|panel| !used(panel.id))
        {
            panel.name = name.to_owned();
            return panel.id;
        }
        self.layout.add(name, Kind::Gauges)
    }

    /// The panel of gauges called `name`, made if there is none: where a
    /// script shows a gauge, as a channel's tab, by the panel's name.
    pub(in crate::tab) fn gauges_panel_named(&mut self, name: &str) -> u32 {
        let found = (self.layout.panels.iter()).find(|panel| {
            panel.kind == Kind::Gauges && panel.name.eq_ignore_ascii_case(name.trim())
        });
        match found {
            Some(panel) => panel.id,
            None => self.layout.add(name.trim(), Kind::Gauges),
        }
    }

    /// Whether a gauge belongs in the panel `id`: the one it was put in, by
    /// its name, or the first of the gauges' panels if it was put in none
    /// or in one there is not.
    pub(in crate::tab) fn gauge_is_in(&self, gauge: &panels::Gauge, id: u32) -> bool {
        self.gauges_panel_of(&gauge.panel) == Some(id)
    }

    /// The panel of gauges of this name, else the first of them.
    pub(in crate::tab) fn gauges_panel_of(&self, name: &str) -> Option<u32> {
        let of_gauges = |panel: &&PanelSpec| panel.kind == Kind::Gauges;
        let named = (self.layout.panels.iter())
            .filter(of_gauges)
            .find(|panel| !name.trim().is_empty() && panel.name.eq_ignore_ascii_case(name.trim()));
        named
            .or_else(|| self.layout.panels.iter().find(of_gauges))
            .map(|panel| panel.id)
    }

    /// Names the panels of the gauges of rules written before gauges were
    /// put in panels by name, which say the panel's id; and saves them so.
    pub(in crate::tab) fn name_gauge_panels(&mut self) {
        let mut named = false;
        for gauge in &mut self.rules.gauges {
            let Some(id) = gauge
                .panel
                .strip_prefix('#')
                .and_then(|id| id.parse::<u32>().ok())
            else {
                continue;
            };
            gauge.panel =
                (self.layout.panel(id)).map_or_else(String::new, |panel| panel.name.clone());
            named = true;
        }
        if let (true, Some(profiles)) = (named, &self.profiles) {
            let _ = self
                .rules
                .save(&profiles.rules_path(self.profile.as_deref()));
        }
    }

    /// Whether a gauge is switched on: its place, its folders and its tags.
    pub(in crate::tab) fn gauge_on(&self, gauge: &panels::Gauge) -> bool {
        (self.scripts.switches()).active(muddie_script::Kind::Gauge, &gauge.belongs)
    }

    /// The gauges switched on, said, as Alt+0 says them.
    pub(in crate::tab) fn gauges_said(&self) -> String {
        self.gauges.summary_of(|gauge| self.gauge_on(gauge))
    }

    /// Where the gauge of this key is among those of the editor, if it is
    /// one of them: its key is its place.
    fn gauge_made(&self, key: &str) -> Option<usize> {
        let gauges = &self.rules.gauges;
        (0..gauges.len()).find(|&index| crate::rules::RuleList::place(gauges, index) == key)
    }

    /// Whether a panel is not there for who listens: one of gauges, which
    /// are asked for, and say what changes, without it.
    pub(in crate::tab) fn unreached(&self, index: usize) -> bool {
        self.voice.screen_reader() && self.layout.panels[index].kind == Kind::Gauges
    }

    /// Draws a part of a place: not there for who listens, if it is
    /// `unreached`.
    pub(in crate::tab) fn part<R>(
        &mut self,
        ui: &mut egui::Ui,
        (unreached, builder): (bool, egui::UiBuilder),
        add: impl FnOnce(&mut Self, &mut egui::Ui) -> R,
    ) -> R {
        match unreached {
            true => widgets::unreached(ui, builder, |ui| add(self, ui)).inner,
            false => ui.scope_builder(builder, |ui| add(self, ui)).inner,
        }
    }

    /// The gauges of a panel in a row, or how to get some.
    pub(in crate::tab) fn gauges_body(&mut self, ui: &mut egui::Ui, id: u32) {
        // In the order they have in the editor, whichever the MUD
        // reported first.
        let places: Vec<String> = (0..self.rules.gauges.len())
            .map(|index| crate::rules::RuleList::place(&self.rules.gauges, index))
            .collect();
        (self.gauges).arrange(|key| places.iter().position(|place| place == key));
        let (any, pressed) = self.gauges.show(
            ui,
            |gauge| self.gauge_on(gauge) && self.gauge_is_in(gauge, id),
            |gauge| self.gauge_made(&gauge.key).is_some(),
        );
        if let Some(key) = pressed {
            self.edit_gauge_here(&key);
        }
        if any {
            // The way to change them, at the corner, out of their way.
            return;
        }
        ui.horizontal_wrapped(|ui| {
            widgets::page_note(ui, tr("No gauges here yet."));
            if widgets::quiet_button(ui, tr("Add gauges")).clicked() {
                self.open_gauges(id);
            }
        });
    }

    /// Opens the details of a gauge made in the editor over the game, to
    /// change it where it is shown.
    pub(in crate::tab) fn edit_gauge_here(&mut self, key: &str) {
        let Some(index) = self.gauge_made(key) else {
            return;
        };
        if !self.editor.open {
            self.editor.draft = self.rules.clone();
            self.editor.seen = self.rules.clone();
            self.editor.drafting = true;
        }
        self.editor.gauge_here = Some(index);
    }

    /// The details of the gauge opened over the game: the same as in the
    /// editor, saved the same way, with the way to the editor.
    pub(in crate::tab) fn gauge_window(&mut self, ctx: &egui::Context) {
        let Some(index) = self.editor.gauge_here else {
            return;
        };
        if index >= self.editor.draft.gauges.len() || self.editor.open {
            self.editor.gauge_here = None;
            return;
        }
        let (mut open, mut delete, mut editor) = (true, false, false);
        let name = self.editor.draft.gauges[index].shown_name().to_owned();
        widgets::dialog(
            ctx,
            "gauge here",
            &name,
            &mut open,
            crate::theme::size::DIALOG_M,
            |ui| {
                let room = (ui.available_height() - crate::theme::size::CONTROL - 16.0).max(0.0);
                egui::ScrollArea::vertical()
                    .max_height(room)
                    .min_scrolled_height(0.0)
                    .show(ui, |ui| {
                        widgets::keep_clear_of_bar(ui);
                        delete = self.gauge_detail(ui, index);
                        widgets::reveal_focus(ui);
                    });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    editor = widgets::quiet_button(ui, tr("Open in the editor")).clicked();
                });
                if delete || editor {
                    ui.close();
                }
            },
        );
        if delete {
            self.editor.draft.gauges.remove(index);
        }
        if !open {
            self.editor.gauge_here = None;
        }
        // Saved as the editor saves: when the changes stop, and on closing.
        self.rules_autosave(ctx, open);
        if editor {
            self.open_automation(automation::GAUGES);
            self.select_rule(automation::GAUGES, index);
        }
    }

    /// Goes to the gauges in the editor, on the first of this panel's.
    pub(in crate::tab) fn open_gauges(&mut self, panel: u32) {
        self.open_automation(automation::GAUGES);
        let here = |gauge: &crate::rules::Gauge| self.gauges_panel_of(&gauge.panel) == Some(panel);
        if let Some(index) = self.editor.draft.gauges.iter().position(here) {
            self.select_rule(automation::GAUGES, index);
        }
    }
}
