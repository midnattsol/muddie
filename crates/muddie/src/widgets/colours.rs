//! Colours to choose.

use super::*;

/// A group of colour choices with one Tab stop. Arrows, Home and End
/// move and select just as they do within a row of tabs.
pub fn colour_choices<'a, T: PartialEq>(
    ui: &mut Ui,
    label: &str,
    current: &T,
    choices: impl IntoIterator<Item = (T, Option<Color32>, &'a str)>,
) -> Option<T> {
    let choices: Vec<_> = choices.into_iter().collect();
    let selected = choices.iter().position(|(value, _, _)| value == current);
    let group = egui::UiBuilder::new()
        .accessibility_role(Role::RadioGroup)
        .accessibility_label(label);
    let mut picked = None;
    ui.scope_builder(group, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
            let mut buttons = Vec::with_capacity(choices.len());
            for (index, (_, colour, name)) in choices.iter().enumerate() {
                let stop = index == selected.unwrap_or(0) && is_reached(ui);
                let button = swatch(ui, *colour, selected == Some(index), stop, name);
                if button.clicked() {
                    picked = Some(index);
                }
                buttons.push(button);
            }
            picked = choice_keys(ui, &buttons).or(picked);
        });
    });
    let (value, _, _) = choices.into_iter().nth(picked?)?;
    Some(value)
}

/// A colour or the empty ring struck through for no colour.
fn swatch(
    ui: &mut Ui,
    colour: Option<Color32>,
    selected: bool,
    stop: bool,
    label: &str,
) -> Response {
    let theme = theme::current();
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.0), buttons::choice_sense(stop));
    response
        .widget_info(|| WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), selected, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if let Some(colour) = colour {
            painter.circle_filled(rect.center(), 8.0, colour);
        } else {
            let line = Stroke::new(1.3, theme.text_faint);
            painter.circle_stroke(rect.center(), 7.5, line);
            let reach = vec2(5.3, -5.3);
            painter.line_segment([rect.center() - reach, rect.center() + reach], line);
        }
        if selected || response.hovered() {
            let ring = if selected {
                theme.text
            } else {
                theme.text_faint
            };
            painter.circle_stroke(rect.center(), 11.0, Stroke::new(1.5, ring));
        }
        if response.has_focus() {
            paint_focus_ring(
                painter,
                rect,
                theme::tokens::corner(theme::tokens::RADIUS_PILL),
            );
        }
    }
    name_tip(response, label)
}
