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
    let return_focus = modal_id.with("return focus");
    if !*open {
        restore_focus(ctx, return_focus);
        return None;
    }
    // A stored None is also an open dialog, entered without any focus.
    let first_frame = ctx.data(|data| data.get_temp::<Option<egui::Id>>(return_focus).is_none());
    if first_frame {
        let previous = ctx.memory(|memory| memory.focused());
        ctx.data_mut(|data| data.insert_temp(return_focus, previous));
    }

    let theme = theme::current();
    let screen = ctx.content_rect().size();
    let mut frame = theme::frame::modal(&theme);
    if screen.x < 520.0 || screen.y < 380.0 {
        frame.inner_margin = Margin::same(10);
    }
    let body = screen - frame.total_margin().sum() - vec2(20.0, 20.0);
    let mut closed = false;
    // A screen reader says it is a dialog, and its name.
    let modal = egui::Modal::new(modal_id)
        .area(egui::Modal::default_area(modal_id).accessible_name(title))
        .backdrop_color(theme.scrim)
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(width.min(body.x).max(0.0));
            ui.set_max_height(body.y.max(0.0));
            ui.horizontal(|ui| {
                let heading = RichText::new(title)
                    .font(theme::text::dialog_title())
                    .color(theme.text);
                let room = (ui.available_width() - 24.0 - ui.spacing().item_spacing.x).max(0.0);
                let shown = ui
                    .allocate_ui_with_layout(
                        vec2(room, 24.0),
                        Layout::left_to_right(Align::Center),
                        |ui| ui.add(egui::Label::new(heading).selectable(false).truncate()),
                    )
                    .inner;
                super::heading_role(ui, &shown, title);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let close = close_button(ui, crate::i18n::tr("Close"), 24.0);
                    closed = close.clicked();
                    // On open, move focus into the dialog so keyboard and
                    // screen-reader users never stay trapped behind the modal.
                    // `add_contents` runs after and may override focus to a
                    // primary field inside the dialog.
                    if keyboard_in_use(ui.ctx()) {
                        if first_frame || ui.memory(|memory| memory.focused().is_none()) {
                            close.request_focus();
                        }
                    } else if first_frame {
                        ui.memory_mut(|memory| memory.stop_text_input());
                    }
                });
            });
            ui.add_space(theme::tokens::SPACE_MD);
            add_contents(ui)
        });
    if closed || modal.should_close() {
        *open = false;
        restore_focus(ctx, return_focus);
    }
    Some(modal.inner)
}

fn restore_focus(ctx: &egui::Context, id: egui::Id) {
    if let Some(previous) = ctx
        .data_mut(|data| data.remove_temp::<Option<egui::Id>>(id))
        .flatten()
    {
        ctx.memory_mut(|memory| memory.request_focus(previous));
        // egui excludes the layer underneath a modal from focus until
        // the end of the next pass. It can drop this request as it draws.
        let pass = ctx.cumulative_pass_nr();
        ctx.data_mut(|data| data.insert_temp(pending_focus(), (pass, previous)));
        ctx.request_repaint();
    }
}

fn pending_focus() -> egui::Id {
    egui::Id::unique("focus after closing a dialog")
}

/// After drawing the window, retry a dropped request once. A new focus
/// chosen by the user or a field on the destination page takes priority.
pub fn after_dialog(ctx: &egui::Context) {
    let Some((pass, target)) = ctx.data(|data| data.get_temp::<(u64, egui::Id)>(pending_focus()))
    else {
        return;
    };
    if ctx.cumulative_pass_nr() > pass {
        ctx.data_mut(|data| data.remove::<(u64, egui::Id)>(pending_focus()));
        if ctx.memory(|memory| memory.focused().is_none())
            && let Some(control) = ctx.read_response(target)
            && control.enabled()
        {
            control.request_focus();
            ctx.request_repaint();
        }
    }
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
    dialog(ctx, id, title, open, width, |ui| {
        egui::ScrollArea::vertical()
            .id_salt((id, "scroll"))
            .max_height(ui.available_height().min(620.0))
            .min_scrolled_height(0.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                keep_clear_of_bar(ui);
                let inner = add_contents(ui);
                reveal_focus(ui);
                inner
            })
            .inner
    })
}
