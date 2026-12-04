//! A window over the rest, to answer before going on.

use super::*;

/// A dialog over the window, which is dimmed behind it: a title, a cross
/// to close it, and the contents. Escape and a click outside close it too.
///
/// Captures the previously focused widget when opened and restores focus to
/// it when closed. Moves initial keyboard focus into the dialog on open.
pub fn dialog<R>(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    open: &mut bool,
    width: f32,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let modal_id = egui::Id::unique(id);
    let was_open_id = modal_id.with("was open");
    let return_focus_id = modal_id.with("return focus");

    if !*open {
        let was_open = ctx
            .data_mut(|data| data.remove_temp::<bool>(was_open_id))
            .unwrap_or(false);
        if was_open
            && let Some(previous) = ctx
                .data_mut(|data| data.remove_temp::<Option<egui::Id>>(return_focus_id))
                .flatten()
        {
            ctx.memory_mut(|memory| memory.request_focus(previous));
        }
        return None;
    }

    let first_frame = !ctx
        .data(|data| data.get_temp::<bool>(was_open_id))
        .unwrap_or(false);
    if first_frame {
        if let Some(previous) = ctx.memory(|memory| memory.focused()) {
            ctx.data_mut(|data| data.insert_temp(return_focus_id, Some(previous)));
        }
        ctx.data_mut(|data| data.insert_temp(was_open_id, true));
    }

    let theme = theme::current();
    let frame = theme::frame::modal(&theme);
    let mut closed = false;
    let width = width.min(ctx.content_rect().width() - 80.0).max(240.0);
    // A screen reader says it is a dialog, and its name.
    let modal = egui::Modal::new(modal_id)
        .area(egui::Modal::default_area(modal_id).accessible_name(title))
        .backdrop_color(theme.scrim)
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                let heading = RichText::new(title)
                    .font(theme::text::dialog_title())
                    .color(theme.text);
                let shown = ui.add(egui::Label::new(heading).selectable(false));
                super::heading_role(ui, &shown, title);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let close = close_button(ui, crate::i18n::tr("Close"), 24.0);
                    closed = close.clicked();
                    // On open, move focus into the dialog so keyboard and
                    // screen-reader users never stay trapped behind the modal.
                    // `add_contents` runs after and may override focus to a
                    // primary field inside the dialog.
                    if first_frame {
                        if keyboard_in_use(ui.ctx()) {
                            close.request_focus();
                        } else if let Some(prev) = ui.memory(|memory| memory.focused()) {
                            ui.memory_mut(|memory| memory.surrender_focus(prev));
                        }
                    } else if keyboard_in_use(ui.ctx())
                        && ui.memory(|memory| memory.focused().is_none())
                    {
                        close.request_focus();
                    }
                });
            });
            ui.add_space(theme::tokens::SPACE_MD);
            add_contents(ui)
        });
    if closed || modal.should_close() {
        *open = false;
        ctx.data_mut(|data| {
            data.remove_temp::<bool>(was_open_id);
        });
        if let Some(previous) = ctx
            .data_mut(|data| data.remove_temp::<Option<egui::Id>>(return_focus_id))
            .flatten()
        {
            ctx.memory_mut(|memory| memory.request_focus(previous));
        }
    }
    Some(modal.inner)
}

/// A [`dialog`] whose body scrolls vertically within the available viewport
/// height, so tall content remains reachable on short screens or high UI scale.
pub fn scrollable_dialog<R>(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    open: &mut bool,
    width: f32,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let max_height = (ctx.content_rect().height() - 160.0).clamp(200.0, 620.0);
    dialog(ctx, id, title, open, width, |ui| {
        egui::ScrollArea::vertical()
            .id_salt((id, "scroll"))
            .max_height(max_height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                keep_clear_of_bar(ui);
                add_contents(ui)
            })
            .inner
    })
}
