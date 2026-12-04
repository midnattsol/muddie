//! The saved profiles to pick: as cards, as rows, with a coloured initial.

use super::*;

/// A saved profile to pick, as a card: a coloured initial, its name,
/// where it leads.
pub fn profile_card(ui: &mut Ui, width: f32, name: &str, place: &str) -> Response {
    let theme = theme::current();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 68.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    // Where it leads, as it is seen under its name.
    (ui.ctx()).accesskit_node_builder(response.id, |node| node.set_description(place));
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered() || response.has_focus();
        let lift = ui.ctx().animate_bool_with_time(response.id, hovered, 0.12);
        let hue = profile_hue(name);
        let painter = ui.painter();
        let radius = theme::tokens::corner(theme::tokens::RADIUS_XL);
        let fill = theme::mix(theme.raised, theme.hover, lift);
        painter.rect_filled(rect, radius, fill);
        let edge = theme::mix(theme.border, hue, lift * 0.7);
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, edge),
            egui::StrokeKind::Inside,
        );
        let tile =
            egui::Rect::from_center_size(rect.left_center() + vec2(35.0, 0.0), Vec2::splat(40.0));
        initial_tile(painter, tile, name, fill);
        let clip_painter = painter.with_clip_rect(rect.shrink2(vec2(12.0, 0.0)));
        two_lines(
            &clip_painter,
            rect.left() + 68.0,
            rect.center().y,
            (name, 14.5),
            (place, 12.5),
        );
        if response.has_focus() {
            paint_focus_ring(painter, rect, radius);
        }
    }
    response
}

/// A saved profile in the list of the Profiles window: its coloured
/// initial, its name and where it leads, lit up when chosen or under the
/// pointer, and a dot when a session plays with it.
pub fn profile_row(ui: &mut Ui, selected: bool, name: &str, place: &str, in_use: bool) -> Response {
    let theme = theme::current();
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
    let said = match in_use {
        true => format!("{name}, {place}, {}", crate::i18n::tr("In use")),
        false => format!("{name}, {place}"),
    };
    chosen_info(&response, Role::Tab, ui.is_enabled(), selected, &said);
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let hovered = response.hovered() || response.has_focus();
    let fill = match (selected, hovered) {
        (true, _) => theme.raised,
        (false, true) => theme.raised.gamma_multiply(0.6),
        (false, false) => Color32::TRANSPARENT,
    };
    let painter = ui.painter();
    let radius = theme::tokens::corner(theme::tokens::RADIUS_MD);
    painter.rect_filled(rect, radius, fill);
    let tile =
        egui::Rect::from_center_size(rect.left_center() + vec2(24.0, 0.0), Vec2::splat(32.0));
    initial_tile(
        painter,
        tile,
        name,
        theme::mix(theme.surface, fill, fill.a() as f32 / 255.0),
    );
    let clip = rect.with_max_x(rect.right() - if in_use { 24.0 } else { 10.0 });
    two_lines(
        &painter.with_clip_rect(clip),
        rect.left() + 50.0,
        rect.center().y,
        (name, 13.5),
        (place, 12.0),
    );
    if in_use {
        painter.circle_filled(rect.right_center() - vec2(14.0, 0.0), 3.5, theme.accent);
    }
    if response.has_focus() {
        paint_focus_ring(painter, rect, radius);
    }
    response
}

/// A profile's initial on a tile of its colour, over `ground`.
pub fn initial_tile(painter: &egui::Painter, tile: egui::Rect, name: &str, ground: Color32) {
    let hue = profile_hue(name);
    let radius = CornerRadius::same((tile.height() * 0.28) as u8);
    painter.rect_filled(tile, radius, theme::mix(ground, hue, 0.22));
    let initial: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
    let size = tile.height() * 0.4;
    painter.text(
        tile.center(),
        egui::Align2::CENTER_CENTER,
        initial,
        theme::font(Weight::Semibold, size),
        hue,
    );
}

/// The colour of a profile: the same name always gets the same one.
fn profile_hue(name: &str) -> Color32 {
    let sum: usize = name.bytes().map(usize::from).sum();
    let palette = theme::current().categorical;
    palette[sum % palette.len()]
}

/// A name, and a line about it under it, starting at `left` and centred
/// on `middle`; the sizes of their type are given with them.
fn two_lines(
    painter: &egui::Painter,
    left: f32,
    middle: f32,
    (name, big): (&str, f32),
    (under, small): (&str, f32),
) {
    let theme = theme::current();
    let at = |dy: f32| egui::pos2(left, middle + dy);
    painter.text(
        at(-9.0),
        egui::Align2::LEFT_CENTER,
        name,
        theme::font(Weight::Medium, big),
        theme.text,
    );
    painter.text(
        at(10.0),
        egui::Align2::LEFT_CENTER,
        under,
        theme::font(Weight::Regular, small),
        theme.text_dim,
    );
}

/// A dot that says at a glance how something is doing.
pub fn status_dot(ui: &mut Ui, colour: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.5, colour);
}
