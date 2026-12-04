//! The icons drawn for buttons, and the logo.

use super::*;

/// The pictures of the small buttons of a toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    /// A target: find where I am.
    Locate,
    /// Four tiles: put in order.
    Tidy,
    /// A square: stop.
    Stop,
    /// Three dots: more.
    More,
    /// A triangle, as on a player: run.
    Play,
    /// A bin: delete.
    Trash,
    /// Three lines: the menu.
    Menu,
    /// A bell: what the client said.
    Bell,
    /// An arrow to a bar at this edge: put away that way.
    Fold(Edge),
    /// An arrow from a bar at this edge: brought back from there.
    Unfold(Edge),
    /// A folder with a plus: a new folder.
    NewFolder,
    /// Two boxes, the front one with a minus: close every folder.
    CollapseAll,
    /// Two boxes, the front one with a plus: open every folder.
    ExpandAll,
}

/// A side of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

/// A small button with a picture. `label` says what it does, to screen
/// readers and on hover; `on` shows it as switched on.
pub fn icon_button(ui: &mut Ui, icon: Icon, label: &str, on: bool) -> Response {
    let theme = theme::current();
    let sense = press_sense(ui);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(theme::size::ICON_BUTTON), sense);
    // `on` only marks it: a button, not a switch.
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let radius = theme::tokens::corner(theme::tokens::RADIUS_SM);
        let hovered = response.hovered() || response.has_focus();
        if on {
            painter.rect_filled(rect, radius, theme.accent.gamma_multiply(0.2));
        } else if hovered {
            painter.rect_filled(rect, radius, theme.hover);
        }
        draw_icon(painter, icon, rect.center(), icon_colour(icon, on, hovered));
        if response.has_focus() {
            paint_focus_ring(painter, rect, radius);
        }
    }
    name_tip(response, label)
}

/// The colour an icon is drawn in: running is green, and deleting red
/// under the pointer or the keyboard; the rest as the button is.
fn icon_colour(icon: Icon, on: bool, hovered: bool) -> Color32 {
    let theme = theme::current();
    match (icon, on, hovered) {
        (Icon::Play, ..) => theme.good,
        // Deleting is red only when it is about to be done.
        (Icon::Trash, _, true) => theme.danger,
        (Icon::Trash, _, false) => theme.text_dim,
        (_, true, _) => theme.accent,
        (_, false, true) => theme.text,
        (_, false, false) => theme.text_dim,
    }
}

/// Draws an icon around a point.
fn draw_icon(painter: &egui::Painter, icon: Icon, centre: egui::Pos2, colour: Color32) {
    let stroke = Stroke::new(1.4, colour);
    match icon {
        Icon::Locate => draw_locate(painter, centre, stroke),
        Icon::Tidy => draw_tidy(painter, centre, stroke),
        Icon::Stop => {
            let square = egui::Rect::from_center_size(centre, Vec2::splat(9.0));
            painter.rect_filled(square, CornerRadius::same(2), colour);
        }
        Icon::More => {
            for step in [-5.0, 0.0, 5.0] {
                painter.circle_filled(centre + vec2(step, 0.0), 1.5, colour);
            }
        }
        Icon::Play => {
            let triangle = vec![
                centre + vec2(-4.0, -6.0),
                centre + vec2(6.0, 0.0),
                centre + vec2(-4.0, 6.0),
            ];
            painter.add(egui::Shape::convex_polygon(triangle, colour, Stroke::NONE));
        }
        Icon::Menu => {
            for step in [-4.5, 0.0, 4.5] {
                painter.line_segment(
                    [centre + vec2(-6.5, step), centre + vec2(6.5, step)],
                    stroke,
                );
            }
        }
        Icon::Bell => draw_bell(painter, centre, stroke),
        Icon::Fold(edge) => draw_fold(painter, centre, stroke, edge, true),
        Icon::Unfold(edge) => draw_fold(painter, centre, stroke, edge, false),
        Icon::NewFolder => {
            draw_folder(painter, centre + vec2(-1.5, 0.5), stroke);
            let plus = centre + vec2(5.5, 3.5);
            painter.line_segment([plus - vec2(3.0, 0.0), plus + vec2(3.0, 0.0)], stroke);
            painter.line_segment([plus - vec2(0.0, 3.0), plus + vec2(0.0, 3.0)], stroke);
        }
        Icon::Trash => draw_trash(painter, centre, stroke),
        Icon::CollapseAll | Icon::ExpandAll => {
            // A box behind, as its top and right edges, and one in front.
            let front = egui::Rect::from_center_size(centre + vec2(-1.5, 1.5), Vec2::splat(9.0));
            let back = front.translate(vec2(3.0, -3.0));
            painter.line_segment([back.left_top(), back.right_top()], stroke);
            painter.line_segment([back.right_top(), back.right_bottom()], stroke);
            painter.rect_stroke(
                front,
                CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Middle,
            );
            let middle = front.center();
            painter.line_segment([middle - vec2(2.5, 0.0), middle + vec2(2.5, 0.0)], stroke);
            if icon == Icon::ExpandAll {
                painter.line_segment([middle - vec2(0.0, 2.5), middle + vec2(0.0, 2.5)], stroke);
            }
        }
    }
}

/// A bar at an edge, and an arrow to it, as ⇥ is for the right, or
/// away from it, as ⇤ is for the left.
fn draw_fold(painter: &egui::Painter, centre: egui::Pos2, stroke: Stroke, edge: Edge, to: bool) {
    let outward = match edge {
        Edge::Left => vec2(-1.0, 0.0),
        Edge::Right => vec2(1.0, 0.0),
        Edge::Top => vec2(0.0, -1.0),
        Edge::Bottom => vec2(0.0, 1.0),
    };
    let bar = centre + outward * 6.0;
    let across = vec2(outward.y, outward.x);
    painter.line_segment([bar + across * 6.0, bar - across * 6.0], stroke);
    let (way, tip) = match to {
        true => (outward, centre + outward * 2.5),
        false => (-outward, centre - outward * 6.0),
    };
    let tail = match to {
        true => centre - outward * 6.0,
        false => centre + outward * 2.5,
    };
    painter.line_segment([tail, tip], stroke);
    painter.line_segment([tip, tip - way * 3.5 + across * 3.5], stroke);
    painter.line_segment([tip, tip - way * 3.5 - across * 3.5], stroke);
}

/// A folder: a box with a tab on its top left.
pub(super) fn draw_folder(painter: &egui::Painter, centre: egui::Pos2, stroke: Stroke) {
    let body = egui::Rect::from_center_size(centre + vec2(0.0, 1.0), vec2(13.0, 9.0));
    painter.rect_stroke(
        body,
        CornerRadius::same(2),
        stroke,
        egui::StrokeKind::Middle,
    );
    let tab = [
        body.left_top(),
        body.left_top() + vec2(1.0, -2.5),
        body.left_top() + vec2(5.0, -2.5),
        body.left_top() + vec2(6.0, 0.0),
    ];
    painter.add(egui::Shape::line(tab.to_vec(), stroke));
}

/// A target: a ring, its centre, and four ticks.
fn draw_locate(painter: &egui::Painter, centre: egui::Pos2, stroke: Stroke) {
    painter.circle_stroke(centre, 5.0, stroke);
    painter.circle_filled(centre, 1.6, stroke.color);
    for direction in [
        vec2(1.0, 0.0),
        vec2(-1.0, 0.0),
        vec2(0.0, 1.0),
        vec2(0.0, -1.0),
    ] {
        painter.line_segment([centre + direction * 5.0, centre + direction * 8.0], stroke);
    }
}

/// Four tiles, set in order.
fn draw_tidy(painter: &egui::Painter, centre: egui::Pos2, stroke: Stroke) {
    for offset in [
        vec2(-3.6, -3.6),
        vec2(3.6, -3.6),
        vec2(-3.6, 3.6),
        vec2(3.6, 3.6),
    ] {
        let tile = egui::Rect::from_center_size(centre + offset, Vec2::splat(5.0));
        painter.rect_stroke(
            tile,
            CornerRadius::same(1),
            stroke,
            egui::StrokeKind::Middle,
        );
    }
}

/// A dome, its rim, and the clapper under it.
fn draw_bell(painter: &egui::Painter, centre: egui::Pos2, stroke: Stroke) {
    let dome: Vec<egui::Pos2> = (0..=12)
        .map(|step| {
            let angle = std::f32::consts::PI * (step as f32 / 12.0);
            centre + vec2(-5.0 * angle.cos(), -5.0 * angle.sin() + 1.5)
        })
        .collect();
    painter.add(egui::Shape::line(dome, stroke));
    painter.line_segment([centre + vec2(-5.0, 1.5), centre + vec2(-5.0, 4.0)], stroke);
    painter.line_segment([centre + vec2(5.0, 1.5), centre + vec2(5.0, 4.0)], stroke);
    painter.line_segment([centre + vec2(-6.5, 4.0), centre + vec2(6.5, 4.0)], stroke);
    painter.circle_filled(centre + vec2(0.0, 6.5), 1.4, stroke.color);
}

/// The lid and its handle, and the bin under them.
fn draw_trash(painter: &egui::Painter, centre: egui::Pos2, stroke: Stroke) {
    painter.line_segment(
        [centre + vec2(-6.5, -4.5), centre + vec2(6.5, -4.5)],
        stroke,
    );
    painter.line_segment(
        [centre + vec2(-2.0, -7.0), centre + vec2(2.0, -7.0)],
        stroke,
    );
    let bin = vec![
        centre + vec2(-4.8, -4.5),
        centre + vec2(-3.8, 7.0),
        centre + vec2(3.8, 7.0),
        centre + vec2(4.8, -4.5),
    ];
    painter.add(egui::Shape::line(bin, stroke));
    for across in [-1.6, 1.6] {
        let thin = Stroke::new(1.1, stroke.color);
        painter.line_segment(
            [centre + vec2(across, -1.5), centre + vec2(across, 4.0)],
            thin,
        );
    }
}

/// Muddie's mark: its icon, `size` across. It is only to be looked at;
/// the name beside it says what it is.
pub fn logo(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    let texture = logo_texture(ui.ctx());
    ui.painter()
        .image(texture.id(), rect, whole, Color32::WHITE);
}

/// The icon made into a texture once, and kept.
fn logo_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let id = egui::Id::unique("muddie logo");
    if let Some(texture) = ctx.data(|data| data.get_temp::<egui::TextureHandle>(id)) {
        return texture;
    }
    let icon =
        eframe::icon_data::from_png_bytes(crate::brand::ICON_PNG).expect("the icon is a PNG");
    let size = [icon.width as usize, icon.height as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
    let smooth = egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
    let texture = ctx.load_texture("muddie logo", image, smooth);
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    texture
}

/// A soft light that fades out from `centre`, as wide and tall as `radii`.
pub fn glow(painter: &egui::Painter, centre: egui::Pos2, radii: Vec2, colour: Color32) {
    const STEPS: u32 = 64;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(centre, colour);
    // A ring halfway at a quarter strength makes the light fall off softly.
    for (reach, strength) in [(0.5, 0.3), (1.0, 0.0)] {
        for step in 0..STEPS {
            let angle = step as f32 / STEPS as f32 * std::f32::consts::TAU;
            let offset = vec2(angle.cos() * radii.x, angle.sin() * radii.y) * reach;
            mesh.colored_vertex(centre + offset, colour.gamma_multiply(strength));
        }
    }
    for step in 0..STEPS {
        let next = (step + 1) % STEPS;
        let (inner, inner_next) = (1 + step, 1 + next);
        let (outer, outer_next) = (1 + STEPS + step, 1 + STEPS + next);
        mesh.add_triangle(0, inner, inner_next);
        mesh.add_triangle(inner, outer, outer_next);
        mesh.add_triangle(inner, outer_next, inner_next);
    }
    painter.add(mesh);
}
