//! Drawing a part of the window after what is above it, though it is laid
//! out first: the keyboard goes through what is drawn in the order it is
//! drawn, and should go through the window as it is read, top to bottom.

use super::*;

/// Draws `above` in `ui`, leaving room at the bottom, and then `below` in
/// that room, which takes the bottom of `ui` as a panel does: what is
/// below is reached last with Tab, where it is seen. The room is as tall
/// as `below` said it was the time before, the height it returns; when
/// that changes, the pass is drawn again, so it is never seen wrong.
pub fn below_last<S, R>(
    ui: &mut Ui,
    id: egui::Id,
    state: &mut S,
    above: impl FnOnce(&mut S, &mut Ui) -> R,
    below: impl FnOnce(&mut S, &mut Ui) -> f32,
) -> R {
    let whole = ui.available_rect_before_wrap();
    let previous = ui.data(|data| data.get_temp::<f32>(id)).unwrap_or(0.0);
    let room = previous.clamp(0.0, whole.height().max(0.0));
    let upper = egui::Rect::from_min_max(whole.min, egui::pos2(whole.max.x, whole.max.y - room));
    let shown = ui
        .scope_builder(egui::UiBuilder::new().max_rect(upper), |ui| {
            above(state, ui)
        })
        .inner;
    let height = ui
        .scope_builder(egui::UiBuilder::new().max_rect(whole), |ui| {
            below(state, ui)
        })
        .inner;
    if (height - previous).abs() > 0.5 {
        ui.data_mut(|data| data.insert_temp(id, height));
        ui.ctx().request_discard("the room at the bottom changed");
    }
    ui.advance_cursor_after_rect(whole);
    shown
}

/// Notes whether the keyboard or the pointer was used last: call it once a
/// frame, before anything is drawn.
pub fn note_input(ctx: &egui::Context) {
    let (keys, pointer) = ctx.input(|input| {
        let keys = (input.events.iter()).any(|event| {
            matches!(
                event,
                egui::Event::Key { pressed: true, .. } | egui::Event::AccessKitActionRequest(_)
            )
        });
        (keys, input.pointer.any_pressed())
    });
    if keys || pointer {
        ctx.data_mut(|data| data.insert_temp(keyboard_id(), keys && !pointer));
    }
}

/// Whether the keyboard was used last rather than the pointer: what opens
/// then puts the keyboard in itself, where it is seen. Opened with the
/// pointer, nothing is marked until the keyboard is used.
pub fn keyboard_in_use(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp(keyboard_id()))
        .unwrap_or(false)
}

fn keyboard_id() -> egui::Id {
    egui::Id::unique("keyboard in use")
}

/// Draws the left and right parts of a row in reading order. Measure
/// each part at its natural height, then centre the shorter one. Feeding
/// a wrapped row's total height back into its first line would make it
/// grow and request another pass forever.
pub fn right_last<S>(
    ui: &mut Ui,
    id: egui::Id,
    state: &mut S,
    left: impl FnOnce(&mut S, &mut Ui),
    right: impl FnOnce(&mut S, &mut Ui),
) {
    let known = ui.data(|data| data.get_temp::<(f32, Vec2)>(id));
    let (left_height, right_size) = known.unwrap_or_default();
    let row = ui.available_rect_before_wrap();
    let room = right_size.x.min(row.width());
    let height = left_height.max(right_size.y);
    let at = |part_height: f32| row.top() + (height - part_height) * 0.5;
    let gap = ui.spacing().item_spacing.x;
    let left_size = vec2((row.width() - room - gap).max(0.0), 0.0);
    let start = egui::Rect::from_min_size(egui::pos2(row.left(), at(left_height)), left_size);
    let layout = Layout::left_to_right(Align::Center);
    let mut first = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(start)
            .layout(layout.with_main_wrap(true)),
    );
    left(state, &mut first);
    let tall = first.min_rect().height();

    // Measure the actions from the right edge on the first pass, before
    // we know how much space to reserve for them.
    let (width, end_layout) = match known {
        Some(_) => (room, layout),
        None => (row.width(), Layout::right_to_left(Align::Center)),
    };
    let end = egui::Rect::from_min_size(
        egui::pos2(row.right() - width, at(right_size.y)),
        vec2(width, 0.0),
    );
    let mut last = ui.new_child(egui::UiBuilder::new().max_rect(end).layout(end_layout));
    right(state, &mut last);
    let measured = last.min_rect().size();
    if (tall - left_height).abs() > 0.5 || (measured - right_size).abs().max_elem() > 0.5 {
        ui.data_mut(|data| data.insert_temp(id, (tall, measured)));
        ui.ctx().request_discard("a row's parts changed size");
    }
    ui.advance_cursor_after_rect(egui::Rect::from_min_size(
        row.min,
        vec2(row.width(), tall.max(measured.y)),
    ));
}

/// Reveal controls reached by Tab or a screen reader in a scroll area.
/// Scrolling by hand stays put until focus changes again.
pub fn reveal_focus(ui: &Ui) {
    reveal_focus_in(ui, &[]);
}

/// When several columns scroll together, show the focused column in full
/// if it fits. On narrower screens prioritise the actual control.
pub fn reveal_focus_in(ui: &Ui, columns: &[egui::Rect]) {
    if keyboard_in_use(ui.ctx())
        && let Some(id) = ui.memory(|memory| memory.focused())
        && let Some(control) = ui.ctx().read_response(id)
        && control.gained_focus()
        && control.layer_id == ui.layer_id()
        && ui.min_rect().contains(control.rect.center())
    {
        let target = columns
            .iter()
            .find(|column| {
                column.width() <= ui.clip_rect().width() && column.contains(control.rect.center())
            })
            .copied()
            .unwrap_or(control.rect);
        if !ui.clip_rect().contains_rect(target) {
            ui.scroll_to_rect_animation(
                target.expand(4.0),
                None,
                egui::style::ScrollAnimation::none(),
            );
        }
    }
}

/// Gives the keyboard to `response` when `now` asks it, and again each
/// time it is drawn until it has it: what had the keyboard may be gone,
/// and a pass drawn again would lose the asking. `key` names the asking,
/// and is the same every time, as the id of `response` may not be when
/// what is before it changes.
pub fn focus_until_there(ui: &Ui, key: egui::Id, response: &Response, now: bool) {
    if now {
        ui.data_mut(|data| data.insert_temp(key, true));
    }
    if ui.data(|data| data.get_temp::<bool>(key)).unwrap_or(false) {
        match response.has_focus() {
            true => ui.data_mut(|data| {
                data.remove_temp::<bool>(key);
            }),
            false => response.request_focus(),
        }
    }
}

/// F6 and Shift+F6 go round `zones`, the parts of a page, as in other
/// programs: each the widget the keyboard goes to in it, and where it is,
/// to tell which part the keyboard is in now.
pub fn go_round(ui: &Ui, zones: &[(egui::Id, egui::Rect)]) {
    let (back, on) = ui.input_mut(|input| {
        (
            crate::shortcuts::PREVIOUS_ZONE.pressed(input),
            crate::shortcuts::NEXT_ZONE.pressed(input),
        )
    });
    if !(on || back) || zones.is_empty() {
        return;
    }
    let focused = ui.memory(|memory| memory.focused());
    let at = focused.and_then(|focused| {
        (zones.iter().position(|(id, _)| *id == focused)).or_else(|| {
            let place = ui.ctx().read_response(focused)?.rect.center();
            zones.iter().position(|(_, area)| area.contains(place))
        })
    });
    let count = zones.len();
    let to = match (at, back) {
        (Some(at), false) => (at + 1) % count,
        (Some(at), true) => (at + count - 1) % count,
        (None, _) => 0,
    };
    ui.memory_mut(|memory| memory.request_focus(zones[to].0));
}
