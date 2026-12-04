//! The keys of Muddie's shortcuts, in the settings: each with its keys,
//! to choose others, add some, leave it without, or give it its own back.

use super::*;

impl App {
    /// Gives a shortcut the keys `keys`, as the player chooses them on this
    /// page or an AI does: kept, and in use at once; or what is wrong.
    pub(super) fn choose_keys(
        &mut self,
        id: &str,
        keys: &[crate::shortcuts::Press],
    ) -> Result<(), String> {
        match crate::shortcuts::chosen(id, keys)? {
            Some(kept) => self.settings.shortcuts.insert(id.to_owned(), kept),
            None => self.settings.shortcuts.remove(id),
        };
        let ctx = self.ctx.clone();
        self.apply_settings(&ctx);
        Ok(())
    }

    /// Muddie's shortcuts by where they work, each with the keys it is
    /// pressed with: pressed, the next keys are its; and beside it, to add
    /// other keys, to leave it without, and to give it its own back.
    pub(super) fn keys_settings(&mut self, ui: &mut Ui) {
        widgets::page_note(
            ui,
            tr(
                "Press a shortcut's keys to choose others, then the keys; Escape keeps them. Its menu (Shift+F10) adds more keys, leaves it without, or resets it. A macro on the same keys goes before it, and keys a script chooses go before these.",
            ),
        );
        for place in crate::shortcuts::Place::ALL {
            widgets::caption(ui, place.title());
            widgets::group(ui, |ui| {
                for shortcut in crate::shortcuts::ALL
                    .iter()
                    .filter(|shortcut| shortcut.place == place)
                {
                    self.shortcut_row(ui, *shortcut);
                }
            });
        }
    }

    /// The row of a shortcut in the settings: pressed, other keys are
    /// chosen for it; its menu adds keys, leaves it without, or gives it
    /// its own back.
    fn shortcut_row(&mut self, ui: &mut Ui, shortcut: crate::shortcuts::Shortcut) {
        let does = shortcut.about();
        let recording = self.recording_shortcut.map(|(id, _)| id) == Some(shortcut.id);
        let shown = match recording {
            true => tr("Press the keys…").to_owned(),
            false => shortcut.all_written(),
        };
        let about =
            (shortcut.script()).map(|script| trf("Chosen by {0}, which goes first.", &[&script]));
        let button = widgets::setting_row(ui, does, about.as_deref(), &mut |ui| {
            widgets::button(ui, &shown)
        });
        // Named by what it does and its keys, not by the row alone.
        let label = trf("{0}: {1}", &[does, &shown]);
        (ui.ctx()).accesskit_node_builder(button.id, |node| {
            node.set_label(label);
            node.set_description(tr(
                "Press to choose other keys. Its menu adds keys, leaves it without, or resets it.",
            ));
        });
        let (mut add, mut none, mut reset) = (false, false, false);
        widgets::context_menu_of(&button, |ui| {
            add = widgets::menu_item(ui, tr("Add keys…"), "").clicked();
            if !shortcut.chosen_keys().is_empty() {
                none = widgets::menu_item(ui, tr("No keys"), "").clicked();
            }
            if shortcut.is_changed() {
                reset = widgets::menu_item(ui, tr("Reset"), "").clicked();
            }
        });
        if button.clicked() || add {
            self.recording_shortcut = match recording && !add {
                true => None,
                false => Some((shortcut.id, add)),
            };
            self.recording_held = crate::shortcuts::Held::NONE;
            let said = match recording && !add {
                true => trf("{0} kept: {1}.", &[does, &shortcut.all_written()]),
                false => trf("Press the keys for {0}; Escape keeps them.", &[does]),
            };
            self.tabs[self.active].say_again(&said, false);
        }
        if none || reset {
            match none {
                true => (self.settings.shortcuts).insert(shortcut.id.to_owned(), String::new()),
                false => self.settings.shortcuts.remove(shortcut.id),
            };
            self.recording_shortcut = None;
            self.recording_held = crate::shortcuts::Held::NONE;
            self.apply_settings(ui.ctx());
            let said = trf("{0}: {1}.", &[does, &shortcut.all_written()]);
            self.tabs[self.active].say_again(&said, false);
        }
    }

    /// While a shortcut's keys are chosen, takes the next pressed: they
    /// are its if they can be and nothing else of Muddie's that works
    /// where it does has them; Escape keeps those it had. Either way, it
    /// is said.
    pub(super) fn record_shortcut(&mut self, ui: &mut Ui) {
        let Some((id, adding)) = self.recording_shortcut else {
            return;
        };
        let Some(shortcut) = crate::shortcuts::named(id) else {
            self.recording_shortcut = None;
            self.recording_held = crate::shortcuts::Held::NONE;
            return;
        };
        let Some(keys) = self.next_press(ui, shortcut.can_be_alone()) else {
            return;
        };
        let does = shortcut.about();
        let escape = keys == crate::shortcuts::Press::parse("escape").expect("a key");
        let (said, problem) = if escape {
            self.recording_shortcut = None;
            self.recording_held = crate::shortcuts::Held::NONE;
            (
                trf("{0} kept: {1}.", &[does, &shortcut.all_written()]),
                false,
            )
        } else {
            let mut now = match adding {
                true => shortcut.chosen_keys(),
                false => Vec::new(),
            };
            if !now.contains(&keys) {
                now.push(keys);
            }
            match self.choose_keys(id, &now) {
                Ok(()) => {
                    self.recording_shortcut = None;
                    self.recording_held = crate::shortcuts::Held::NONE;
                    (trf("{0}: {1}.", &[does, &shortcut.all_written()]), false)
                }
                Err(wrong) => (wrong, true),
            }
        };
        self.tabs[self.active].say_again(&said, problem);
    }

    /// The next keys pressed, of the keypad or of the main block, taken
    /// so that nothing else acts on them. When `can_be_alone` is true, a
    /// single modifier pressed and released without another key is also
    /// captured (for example Ctrl alone for silencing speech).
    fn next_press(&mut self, ui: &mut Ui, can_be_alone: bool) -> Option<crate::shortcuts::Press> {
        use crate::shortcuts::{Held, Press, Pressed};
        let held = ui.input(|input| Held::of(input.modifiers));
        let keypad = crate::shortcuts::keypad_left();
        let mut pressed = match keypad.first() {
            Some((_, name)) => Some(Press {
                held,
                key: Pressed::Keypad(name),
            }),
            None => ui.input(|input| {
                input.events.iter().find_map(|event| match event {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } => Some(Press {
                        held: Held::of(*modifiers),
                        key: Pressed::Key(*key),
                    }),
                    _ => None,
                })
            }),
        };
        if pressed.is_some() {
            self.recording_held = Held::NONE;
        } else if can_be_alone {
            pressed = self.next_modifier_alone(ui, held);
        }
        // Nothing else acts on keys being chosen.
        if pressed.is_some() {
            ui.input_mut(|input| input.events.clear());
        }
        pressed
    }

    /// Captures a single modifier pressed and released without another key.
    fn next_modifier_alone(
        &mut self,
        ui: &Ui,
        held: crate::shortcuts::Held,
    ) -> Option<crate::shortcuts::Press> {
        use crate::shortcuts::{Held, Press, Pressed};
        let changes: Vec<Held> = ui.input(|input| {
            input
                .events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::ModifiersChanged(modifiers) => Some(Held::of(*modifiers)),
                    _ => None,
                })
                .collect()
        });
        let merge = |current: Held, next: Held| Held {
            ctrl: current.ctrl || next.ctrl,
            alt: current.alt || next.alt,
            shift: current.shift || next.shift,
            cmd: current.cmd || next.cmd,
        };
        let single = |h: Held| {
            [h.ctrl, h.alt, h.shift, h.cmd]
                .into_iter()
                .filter(|down| *down)
                .count()
                == 1
        };
        let steps: Vec<Held> = if changes.is_empty() {
            vec![held]
        } else {
            changes
        };
        for changed in steps {
            if changed != Held::NONE {
                self.recording_held = merge(self.recording_held, changed);
            } else if self.recording_held != Held::NONE {
                let released = std::mem::replace(&mut self.recording_held, Held::NONE);
                if single(released) {
                    return Some(Press {
                        held: released,
                        key: Pressed::Alone,
                    });
                }
            }
        }
        None
    }
}
