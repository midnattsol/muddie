//! The interface's own controls, drawn to the theme instead of taking
//! the toolkit's defaults.

use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Layout, Margin, Response, RichText, Role, Sense,
    Stroke, TextEdit, Ui, Vec2, WidgetInfo, vec2,
};

use crate::theme::{self, Weight};

mod buttons;
mod code;
mod colours;
mod dialog;
mod edges;
mod fields;
mod folders;
mod glyphs;
mod icons;
mod lists;
mod menus;
mod order;
mod profiles;
mod rows;
mod tips;
mod toggles;
mod unreached;

pub use buttons::*;
pub use code::*;
pub use colours::*;
pub use dialog::*;
pub use edges::*;
pub use fields::*;
pub use folders::*;
pub use glyphs::*;
pub use icons::*;
pub use lists::*;
pub use menus::*;
pub use order::*;
pub use profiles::*;
pub use rows::*;
pub use tips::*;
pub use toggles::*;
pub use unreached::*;

/// Paint one line in the space left between icons and shortcuts. Return
/// its right edge, or None if the line was shortened.
pub fn paint_line(
    painter: &egui::Painter,
    rect: egui::Rect,
    text: &str,
    font: egui::FontId,
    colour: Color32,
) -> Option<f32> {
    if rect.width() <= 0.0 {
        return None;
    }
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat::simple(font, colour),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width());
    let line = painter.layout_job(job);
    let at = rect.left_center() - vec2(0.0, line.size().y * 0.5);
    let end = (!line.elided).then_some(at.x + line.size().x);
    painter.with_clip_rect(rect).galley(at, line, colour);
    end
}

/// Paints the unified keyboard focus ring around a custom interactive widget:
/// a 2px stroke in `theme.focus_ring`, drawn outside the rect with a 2px offset.
pub fn paint_focus_ring(painter: &egui::Painter, rect: egui::Rect, radius: CornerRadius) {
    let theme = theme::current();
    let expand = theme::tokens::FOCUS_RING_OFFSET;
    let ring_radius = CornerRadius {
        nw: radius.nw.saturating_add(expand as u8),
        ne: radius.ne.saturating_add(expand as u8),
        sw: radius.sw.saturating_add(expand as u8),
        se: radius.se.saturating_add(expand as u8),
    };
    painter.rect_stroke(
        rect.expand(expand),
        ring_radius,
        Stroke::new(theme::tokens::FOCUS_RING_WIDTH, theme.focus_ring),
        egui::StrokeKind::Outside,
    );
}

#[cfg(test)]
mod tests {
    /// A long script is coloured and laid out once, and kept while it is
    /// not changed: not again every frame it is shown.
    #[test]
    fn code_is_laid_out_again_only_when_it_changes() {
        let ctx = eframe::egui::Context::default();
        let mut built = 0;
        let mut script = "local x = 1\n".repeat(400);
        let frame = |script: &str, built: &mut usize| {
            let mut galley = None;
            let mut output = ctx.run_ui(Default::default(), |ui| {
                let id = eframe::egui::Id::unique("test editor");
                galley = Some(super::cached_layout(ui, id, 500u32, script, || {
                    *built += 1;
                    let font = eframe::egui::FontId::monospace(13.0);
                    crate::luau::highlight(script, &font, &crate::theme::current())
                }));
            });
            output.textures_delta.clear();
            galley.unwrap()
        };
        // The theme is the whole program's, and tests run at the same time
        // may change it, which lays it out again rightly: what is looked
        // at is a frame after another with the same theme.
        let stable = || {
            let generation = crate::theme::generation();
            move || crate::theme::generation() == generation
        };
        let same = stable();
        let first = frame(&script, &mut built);
        let once = built;
        let second = frame(&script, &mut built);
        if same() {
            assert_eq!(built, once);
            assert!(std::sync::Arc::ptr_eq(&first, &second));
        }
        let once = built;
        script.push('x');
        frame(&script, &mut built);
        assert!(built > once);
    }

    /// Every control is one of this module's, so that there is one of
    /// each kind and they all look and behave alike: nothing else makes
    /// a button, a list, a tick or a number field of its own.
    #[test]
    fn controls_are_made_here_and_nowhere_else() {
        let raw = [
            "ui.button(",
            "Button::new(",
            "ui.small_button(",
            ".selectable_label(",
            ".selectable_value(",
            "ComboBox::from_",
            "DragValue::new(",
            "Slider::new(",
            "ui.checkbox(",
            "ui.radio(",
            ".radio_value(",
            ".toggle_value(",
        ];
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        // Every source file, in every folder, but this module's own.
        let mut files = vec![];
        let mut folders = vec![source];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap().flatten() {
                let path = entry.path();
                let ours = path.ends_with("widgets.rs") || path.ends_with("widgets");
                if ours {
                    continue;
                }
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|kind| kind == "rs") {
                    files.push(path);
                }
            }
        }
        assert!(files.len() > 20, "the sources were not found");
        let mut found = vec![];
        for path in files {
            let text = std::fs::read_to_string(&path).unwrap();
            for (number, line) in text.lines().enumerate() {
                if raw.iter().any(|control| line.contains(control)) {
                    found.push(format!(
                        "{}:{}: {}",
                        path.display(),
                        number + 1,
                        line.trim()
                    ));
                }
            }
        }
        assert!(
            found.is_empty(),
            "use the controls of widgets.rs:\n{}",
            found.join("\n")
        );
    }

    /// All modal dialogs must go through `widgets::dialog` or
    /// `widgets::scrollable_dialog` so backdrop, focus entry/restoration,
    /// width clamping, and framing stay consistent.
    #[test]
    fn modals_are_made_only_in_widgets_dialog() {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = vec![];
        let mut folders = vec![source];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap().flatten() {
                let path = entry.path();
                if path.ends_with("widgets/dialog.rs") || path.ends_with("widgets.rs") {
                    continue;
                }
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|kind| kind == "rs") {
                    files.push(path);
                }
            }
        }
        let mut found = vec![];
        for path in files {
            let text = std::fs::read_to_string(&path).unwrap();
            for (number, line) in text.lines().enumerate() {
                if line.contains("egui::Modal") || line.contains("Modal::new(") {
                    found.push(format!(
                        "{}:{}: {}",
                        path.display(),
                        number + 1,
                        line.trim()
                    ));
                }
            }
        }
        assert!(
            found.is_empty(),
            "use widgets::dialog or widgets::scrollable_dialog:\n{}",
            found.join("\n")
        );
    }

    /// All elevation shadows must come from `theme::frame::shadow` (or its
    /// frame builders) so dark/light alpha scaling stays consistent.
    #[test]
    fn shadows_are_made_only_in_theme() {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = vec![];
        let mut folders = vec![source];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap().flatten() {
                let path = entry.path();
                if path.ends_with("theme")
                    || path.ends_with("theme.rs")
                    || path.ends_with("widgets.rs")
                {
                    continue;
                }
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|kind| kind == "rs") {
                    files.push(path);
                }
            }
        }
        assert!(files.len() > 20, "the sources were not found");
        let raw = ["egui::Shadow", "epaint::Shadow", "Shadow {"];
        let mut found = vec![];
        for path in files {
            let text = std::fs::read_to_string(&path).unwrap();
            for (number, line) in text.lines().enumerate() {
                if raw.iter().any(|pattern| line.contains(pattern)) {
                    found.push(format!(
                        "{}:{}: {}",
                        path.display(),
                        number + 1,
                        line.trim()
                    ));
                }
            }
        }
        assert!(
            found.is_empty(),
            "use theme::frame::shadow or theme::frame builders instead of raw Shadow:\n{}",
            found.join("\n")
        );
    }

    /// `widgets/` is a lower UI layer and must never depend on `crate::panels`.
    #[test]
    fn widgets_never_depend_on_panels() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/widgets");
        let mut found = vec![];
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|kind| kind == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                for (number, line) in text.lines().enumerate() {
                    if line.contains("crate::panels") {
                        found.push(format!(
                            "{}:{}: {}",
                            path.display(),
                            number + 1,
                            line.trim()
                        ));
                    }
                }
            }
        }
        assert!(
            found.is_empty(),
            "widgets/ must not import or call crate::panels:\n{}",
            found.join("\n")
        );
    }

    /// `dialog` clamps width safely even on tiny viewports, moves keyboard
    /// focus into itself on open, and restores focus to the trigger on close.
    #[test]
    fn dialog_clamps_width_and_restores_focus_on_close() {
        let ctx = eframe::egui::Context::default();
        let trigger_id = eframe::egui::Id::unique("dialog trigger");
        let mut measured_width = 0.0_f32;

        // Frame 1: focus the trigger button, simulate keyboard use.
        let mut input = eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(200.0, 200.0),
            )),
            ..Default::default()
        };
        input.events.push(eframe::egui::Event::Key {
            key: eframe::egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: eframe::egui::Modifiers::NONE,
        });
        let mut out = ctx.run_ui(input, |ui| {
            super::note_input(ui.ctx());
            let (_, resp) =
                ui.allocate_exact_size(eframe::egui::vec2(80.0, 30.0), super::Sense::click());
            let trigger = ui.interact(resp.rect, trigger_id, super::Sense::click());
            trigger.request_focus();
        });
        out.textures_delta.clear();
        assert_eq!(ctx.memory(|m| m.focused()), Some(trigger_id));

        // Frame 2: the dialog fits even on a tiny viewport, and focus moves in.
        let mut open = true;
        let tiny = eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(200.0, 200.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(tiny, |ui| {
            super::dialog(ui.ctx(), "test modal", "Test", &mut open, 600.0, |ui| {
                measured_width = ui.available_width();
            });
        });
        out.textures_delta.clear();
        assert!(
            (120.0..200.0).contains(&measured_width),
            "the dialog should leave room for its frame, got {measured_width}"
        );
        assert_ne!(
            ctx.memory(|m| m.focused()),
            Some(trigger_id),
            "focus should move into the dialog on open"
        );

        // Frame 3: close dialog -> focus is restored to trigger_id.
        open = false;
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let (_, resp) =
                ui.allocate_exact_size(eframe::egui::vec2(80.0, 30.0), super::Sense::click());
            let _ = ui.interact(resp.rect, trigger_id, super::Sense::click());
            super::dialog(ui.ctx(), "test modal", "Test", &mut open, 600.0, |_| {});
        });
        out.textures_delta.clear();
        assert_eq!(
            ctx.memory(|m| m.focused()),
            Some(trigger_id),
            "focus should be restored to trigger on dialog close"
        );
    }

    #[test]
    fn wrapped_rows_settle_and_shrink_when_widened() {
        use eframe::egui;
        let ctx = egui::Context::default();
        let mut tall = 0.0;
        for width in [110.0, 400.0] {
            for frame in 0..4 {
                let mut out = ctx.run_ui(Default::default(), |ui| {
                    ui.set_max_width(width);
                    let top = ui.cursor().top();
                    super::right_last(
                        ui,
                        egui::Id::unique("wrapped row"),
                        &mut (),
                        |_, ui| {
                            for _ in 0..2 {
                                ui.allocate_exact_size(
                                    egui::vec2(60.0, 30.0),
                                    egui::Sense::hover(),
                                );
                            }
                        },
                        |_, ui| {
                            ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
                        },
                    );
                    tall = ui.min_rect().bottom() - top;
                });
                out.textures_delta.clear();
                if frame > 1 {
                    assert_eq!(out.platform_output.num_completed_passes, 1);
                    assert!(
                        !out.viewport_output[&egui::ViewportId::ROOT]
                            .repaint_delay
                            .is_zero()
                    );
                }
            }
            if width < 200.0 {
                assert!(tall >= 60.0, "{tall}");
            } else {
                assert_eq!(tall, 30.0);
            }
        }
    }

    /// `right_last` never produces an inverted rect even when the row is narrower
    /// than the right-side widget plus spacing.
    #[test]
    fn right_last_clamps_narrow_rows_without_inverting() {
        let ctx = eframe::egui::Context::default();
        let id = eframe::egui::Id::unique("narrow right_last");
        let mut left_width = -1.0_f32;
        for pass in 0..3 {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                ui.set_max_width(40.0);
                super::right_last(
                    ui,
                    id,
                    &mut left_width,
                    |w, ui| {
                        *w = ui.max_rect().width();
                    },
                    |_, ui| {
                        let _ = ui.allocate_exact_size(
                            eframe::egui::vec2(120.0, 20.0),
                            super::Sense::hover(),
                        );
                    },
                );
            });
            if pass > 0 {
                assert_eq!(out.platform_output.num_completed_passes, 1);
            }
            out.textures_delta.clear();
        }
        assert!(left_width >= 0.0, "left rect must not invert: {left_width}");
    }

    /// `code_editor` error line carries an assertive AccessKit live region.
    #[test]
    fn code_mistake_line_has_assertive_live_region() {
        use egui_kittest::Harness;
        use egui_kittest::kittest::{NodeT, Queryable};

        let mut source = String::from("local x =");
        let mistake = (1usize, String::from("unexpected eof"));
        let mut harness = Harness::new_ui(move |ui| {
            super::code_editor(
                ui,
                "Script",
                &mut source,
                "",
                super::Language::Luau,
                super::CodeHeight::Auto { fewest: 3, most: 6 },
                Some(&mistake),
            );
        });
        harness.step();
        harness.step();
        let node = harness.get_by_label("Line 1: unexpected eof");
        assert_eq!(
            node.accesskit_node().live(),
            eframe::egui::accesskit::Live::Assertive
        );
    }
}
