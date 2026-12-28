//! Rows to choose among: in a sidebar, a list, a group, or as cards.

use super::*;

/// Tells a screen reader `response` is one of several of which one is
/// chosen, as a tab or a row of a list is, and whether it is: chosen, not
/// checked, which egui would make of it.
pub fn chosen_info(response: &Response, role: Role, enabled: bool, chosen: bool, label: &str) {
    response.widget_info(|| WidgetInfo::labeled(role, enabled, label));
    (response.ctx).accesskit_node_builder(response.id, |node| {
        node.clear_toggled();
        node.set_selected(chosen);
    });
}

/// An entry in a sidebar: its name, and a count at the right if given.
pub fn nav_item(ui: &mut Ui, selected: bool, text: &str, count: Option<usize>) -> Response {
    let theme = theme::current();
    let height = 36.0;
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    chosen_info(&response, Role::Tab, ui.is_enabled(), selected, text);
    // How many there are, as it is seen at its right.
    if let Some(count) = count {
        let many = crate::i18n::trn("{0} item", "{0} items", count as u64);
        (ui.ctx()).accesskit_node_builder(response.id, |node| node.set_description(many));
    }
    if ui.is_rect_visible(rect) {
        let fill = match (selected, response.hovered()) {
            (true, _) => theme.raised,
            (false, true) => theme.raised.gamma_multiply(0.6),
            (false, false) => Color32::TRANSPARENT,
        };
        let radius = theme::tokens::corner(theme::tokens::RADIUS_SM);
        let painter = ui.painter();
        painter.rect_filled(rect, radius, fill);
        let colour = if selected { theme.text } else { theme.text_dim };
        let font = if selected {
            theme::text::body_medium()
        } else {
            theme::text::body()
        };
        painter.text(
            rect.left_center() + vec2(theme::tokens::SPACE_LG, 0.0),
            egui::Align2::LEFT_CENTER,
            text,
            font,
            colour,
        );
        if let Some(count) = count.filter(|count| *count > 0) {
            painter.text(
                rect.right_center() - vec2(theme::tokens::SPACE_LG, 0.0),
                egui::Align2::RIGHT_CENTER,
                count.to_string(),
                theme::text::caption(),
                theme.text_faint,
            );
        }
        if response.has_focus() {
            paint_focus_ring(painter, rect, radius);
        }
    }
    response
}

/// A row of a list: a title with a line of detail under it. A row that is
/// not `active` (a rule switched off, say) is shown faded.
pub fn list_row(ui: &mut Ui, selected: bool, title: &str, detail: &str, active: bool) -> Response {
    let row = ListRow {
        title,
        detail,
        selected,
        active,
        ..ListRow::default()
    };
    row.show(ui)
}

/// How tall a row of a list is, with no detail and with one.
pub const ROW_SHORT: f32 = 34.0;
pub const ROW_TALL: f32 = 48.0;
/// How tall a folder's line is.
pub const FOLDER_ROW: f32 = 32.0;

/// How far in each level of folders is.
const INDENT: f32 = 18.0;

/// A row of a list, with all it can have: a title with a line of detail
/// under it and its tags beside it, marked when off, and `depth`
/// folders in, with a line down for each.
#[derive(Default)]
pub struct ListRow<'a> {
    pub title: &'a str,
    pub detail: &'a str,
    /// The detail part by part, each with its picture: shown in place of
    /// `detail`, which is what a screen reader is told.
    pub parts: &'a [(Glyph, String)],
    pub tags: &'a [String],
    pub selected: bool,
    pub active: bool,
    pub depth: usize,
    /// It failed: its title is in the colour of what could not be done.
    pub problem: bool,
    /// Its id, the same every frame, for the keyboard to be put on it.
    pub key: Option<egui::Id>,
    /// It is the one of its list Tab stops at; the others are gone to
    /// with the arrows.
    pub current: bool,
    /// In a tree: its place among those beside it, from 1, and how many
    /// they are. Its level is `depth`.
    pub place: Option<(usize, usize)>,
}

/// Makes a line of a list, `height` tall: clicked, and stopped at by Tab
/// only if it is `current`, as in a tree, where the arrows go through the
/// rest; with `key` as its id, if given.
pub(super) fn list_line(
    ui: &mut Ui,
    height: f32,
    key: Option<egui::Id>,
    current: bool,
) -> Response {
    let size = vec2(ui.available_width(), height);
    let Some(key) = key else {
        return ui.allocate_exact_size(size, Sense::click()).1;
    };
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let sense = match current {
        true => Sense::click(),
        false => Sense::CLICK,
    };
    ui.interact(rect, key, sense)
}

/// While the keyboard is on a line of a list, the arrows are the list's,
/// not for going to what is beside it.
pub fn hold_arrows(ui: &Ui, line: &Response) {
    if line.has_focus() {
        let filter = egui::EventFilter {
            horizontal_arrows: true,
            vertical_arrows: true,
            ..Default::default()
        };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(line.id, filter));
    }
}

/// The room at the right of what scrolls for the bar it scrolls by, which
/// is drawn over what is under it.
const BAR_ROOM: f32 = 14.0;

/// Keeps what is laid out next in `ui`, inside something that scrolls,
/// clear of the bar it scrolls by: switches, counts and highlights are not
/// under it, nor taken by it.
pub fn keep_clear_of_bar(ui: &mut Ui) {
    ui.set_max_width((ui.available_width() - BAR_ROOM).max(0.0));
}

/// How far apart the lines of a list are: their highlights never touch.
pub const LINE_GAP: f32 = 4.0;

/// Under a line of a list, as it is chosen or pointed at: chosen, a fill in
/// the accent with a bar at its left; pointed at, a faint fill; the two
/// never alike, and nothing more where it is chosen.
fn line_backdrop(ui: &Ui, body: egui::Rect, selected: bool, hovered: bool) {
    let theme = theme::current();
    let round = theme::tokens::corner(theme::tokens::RADIUS_MD);
    if selected {
        ui.painter()
            .rect_filled(body, round, theme.accent.gamma_multiply(0.2));
        let bar = egui::Rect::from_min_size(
            body.left_top() + vec2(0.0, 7.0),
            vec2(3.0, (body.height() - 14.0).max(4.0)),
        );
        ui.painter()
            .rect_filled(bar, CornerRadius::same(2), theme.accent);
    } else if hovered {
        ui.painter()
            .rect_filled(body, round, theme.raised.gamma_multiply(0.45));
    }
}

/// Around a line of a list, what is about to act on it: where what is
/// dragged would go, or what a menu open acts on. Unlike the line chosen.
pub fn target_ring(ui: &Ui, rect: egui::Rect) {
    let ring = Stroke::new(1.5, theme::current().accent);
    let round = theme::tokens::corner(theme::tokens::RADIUS_MD);
    ui.painter()
        .rect_stroke(rect.shrink(1.0), round, ring, egui::StrokeKind::Inside);
}

/// Tells a screen reader where a line is in a tree: how deep, and its
/// place among those beside it.
pub(super) fn tree_place(node: &mut egui::accesskit::Node, depth: usize, place: (usize, usize)) {
    node.set_level(depth + 1);
    node.set_position_in_set(place.0);
    node.set_size_of_set(place.1);
}

/// The screen readers of Linux are not told how deep a line of a tree is,
/// nor whether a folder is open: there, both are in its description. On
/// Windows and macOS they are told, and say it themselves, in their own
/// words; said again in ours, it would be heard twice.
const SAID_IN_WORDS: bool = cfg!(target_os = "linux");

/// How deep a line of a tree is, in words, when it is in a folder, where
/// the screen reader is not told otherwise.
pub(super) fn level_words(depth: usize) -> Option<String> {
    (SAID_IN_WORDS && depth > 0).then(|| crate::i18n::trf("level {0}", &[&(depth + 1).to_string()]))
}

/// Whether a folder is open, in words, where the screen reader is not
/// told otherwise.
pub(super) fn folded_words(open: bool) -> Option<&'static str> {
    SAID_IN_WORDS.then(|| match open {
        true => crate::i18n::tr("expanded"),
        false => crate::i18n::tr("collapsed"),
    })
}

impl ListRow<'_> {
    /// Tells a screen reader what the line is, whether it is chosen, and
    /// what is said under its title.
    fn describe(&self, ui: &Ui, response: &Response) {
        // Chosen, not ticked; what it does, and whether it is off, as it is
        // seen under its title and faded.
        let role = match self.place {
            Some(_) => Role::TreeItem,
            None => Role::ListItem,
        };
        response.widget_info(|| WidgetInfo::labeled(role, ui.is_enabled(), self.title));
        (ui.ctx()).accesskit_node_builder(response.id, |node| {
            node.set_selected(self.selected);
            if let Some(place) = self.place {
                tree_place(node, self.depth, place);
            }
            let mut about = vec![self.detail.trim().to_owned()];
            about.extend(self.tags.iter().cloned());
            if !self.active {
                about.push(crate::i18n::tr("Disabled").to_owned());
            }
            about.extend(self.place.and_then(|_| level_words(self.depth)));
            about.retain(|part| !part.is_empty());
            if !about.is_empty() {
                node.set_description(about.join(", "));
            }
        });
    }

    /// Draws under the title the parts of the line, or else its detail.
    fn second_line(
        &self,
        painter: &egui::Painter,
        (left, line_y): (f32, f32),
        theme: &theme::Theme,
    ) {
        let ink = if self.active {
            theme.text_dim
        } else {
            theme.text_faint
        };
        if !self.parts.is_empty() {
            let mut at = left;
            for (glyph, text) in self.parts {
                let mark = paint_glyph(
                    painter,
                    egui::pos2(at, line_y),
                    egui::Align2::LEFT_CENTER,
                    *glyph,
                    10.5,
                    theme.text_faint,
                );
                let words = painter.text(
                    egui::pos2(mark.right() + 5.0, line_y),
                    egui::Align2::LEFT_CENTER,
                    text,
                    theme::font(Weight::Regular, 12.0),
                    ink,
                );
                at = words.right() + 12.0;
            }
        } else if !self.detail.is_empty() {
            painter.text(
                egui::pos2(left, line_y),
                egui::Align2::LEFT_CENTER,
                self.detail,
                theme::font(Weight::Regular, 12.0),
                ink,
            );
        }
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme::current();
        let single = self.detail.is_empty() && self.parts.is_empty();
        let height = if single { ROW_SHORT } else { ROW_TALL };
        let response = list_line(ui, height, self.key, self.current);
        self.describe(ui, &response);
        let Some(body) = line_body(ui, &response, self.depth, self.selected) else {
            return response;
        };
        let painter = ui.painter().with_clip_rect(body.shrink2(vec2(8.0, 0.0)));
        let left = body.left() + 12.0;
        let title_y = if single {
            body.center().y
        } else {
            body.top() + 16.0
        };
        let ink = if self.problem {
            theme.danger
        } else if self.active {
            theme.text
        } else {
            theme.text_dim
        };
        // Keep the state readable even beside a long title or several tags.
        let end = if self.active {
            body.right() - 8.0
        } else {
            off_pill(&painter, body, title_y, &theme) - 6.0
        };
        let title = egui::Rect::from_min_max(
            egui::pos2(left, title_y - 11.0),
            egui::pos2(end, title_y + 11.0),
        );
        let after = paint_line(
            &painter,
            title,
            self.title,
            theme::font(Weight::Medium, 13.5),
            ink,
        );
        if let Some(after) = after {
            let mut at = after + 8.0;
            let tags = painter.with_clip_rect(title);
            for tag in self.tags.iter().filter(|tag| !tag.trim().is_empty()) {
                if at >= end {
                    break;
                }
                at = tag_pill(&tags, egui::pos2(at, title_y), tag.trim()).right() + 4.0;
            }
        }
        self.second_line(&painter, (left, body.top() + 33.0), &theme);
        if after.is_none() {
            return name_tip(response, self.title);
        }
        response
    }
}

/// Draws at the right of a line the pill that says it is off, centred on
/// `title_y`.
fn off_pill(painter: &egui::Painter, body: egui::Rect, title_y: f32, theme: &theme::Theme) -> f32 {
    let galley = painter.layout_no_wrap(
        crate::i18n::tr("Off").to_owned(),
        theme::font(Weight::Medium, 10.5),
        theme.text_faint,
    );
    let pill = egui::Rect::from_min_size(
        egui::pos2(
            body.right() - galley.size().x - 22.0,
            title_y - galley.size().y / 2.0 - 2.0,
        ),
        galley.size() + vec2(12.0, 4.0),
    );
    painter.rect_stroke(
        pill,
        CornerRadius::same(255),
        Stroke::new(1.0, theme.border),
        egui::StrokeKind::Inside,
    );
    painter.galley(pill.min + vec2(6.0, 2.0), galley, theme.text_faint);
    pill.left()
}

/// Keep room for a folder's arrow, editable name, count and switch.
/// Only the visual indent is limited. The accessible tree retains its depth.
fn visible_depth(rect: egui::Rect, depth: usize) -> usize {
    depth.min(((rect.width() - 160.0).max(0.0) / INDENT) as usize)
}

pub fn line_start(rect: egui::Rect, depth: usize) -> f32 {
    rect.left() + INDENT * visible_depth(rect, depth) as f32
}

/// Indentation, selection and keyboard focus are the same for folders and items.
pub(super) fn line_body(
    ui: &Ui,
    response: &Response,
    depth: usize,
    selected: bool,
) -> Option<egui::Rect> {
    let rect = response.rect;
    if !ui.is_rect_visible(rect) {
        return None;
    }
    let guide = Stroke::new(1.0, theme::current().border);
    for level in 0..visible_depth(rect, depth) {
        let x = rect.left() + 14.0 + INDENT * level as f32;
        ui.painter().vline(x, rect.y_range(), guide);
    }
    let body = rect.with_min_x(line_start(rect, depth));
    line_backdrop(ui, body, selected, response.hovered());
    if response.has_focus() {
        paint_focus_ring(
            ui.painter(),
            body,
            theme::tokens::corner(theme::tokens::RADIUS_MD),
        );
    }
    Some(body)
}

/// The colour of a tag, the same wherever it is shown, made from its name
/// as it is compared: tags are told apart at a glance.
pub fn tag_colour(tag: &str) -> Color32 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    crate::rules::tag_key(tag).hash(&mut hasher);
    let palette = theme::current().categorical;
    palette[(hasher.finish() as usize) % palette.len()]
}

fn tag_pill(painter: &egui::Painter, left_centre: egui::Pos2, tag: &str) -> egui::Rect {
    let colour = tag_colour(tag);
    let galley = painter.layout_no_wrap(tag.to_owned(), theme::text::micro(), colour);
    let size = galley.size() + vec2(12.0, 4.0);
    let pill = egui::Rect::from_min_size(left_centre - vec2(0.0, size.y / 2.0), size);
    painter.rect_filled(
        pill,
        theme::tokens::corner(theme::tokens::RADIUS_PILL),
        colour.gamma_multiply(0.14),
    );
    painter.galley(pill.min + vec2(6.0, 2.0), galley, colour);
    pill
}

#[cfg(test)]
mod chosen_tests {
    use super::*;
    use egui::accesskit::Toggled;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    #[test]
    fn a_deep_folder_keeps_its_name_and_level_in_a_narrow_list() {
        let mut ready = false;
        let mut name = "A long folder name".to_owned();
        let mut harness = Harness::new_ui(move |ui| {
            if !std::mem::replace(&mut ready, true) {
                crate::theme::apply(ui.ctx(), &crate::settings::Settings::default()).unwrap();
                return;
            }
            ui.set_width(208.0);
            let folder = FolderRow {
                name: &name,
                depth: 20,
                open: false,
                active: false,
                count: 1,
                selected: true,
                key: None,
                current: true,
                place: Some((1, 1)),
            }
            .show(ui);
            let (field, _) = folder_name_field(
                ui,
                folder.rect,
                20,
                &mut name,
                folder.id.with("edit"),
                |_| None,
            );
            assert!(field.rect.width() >= 32.0 && folder.rect.contains_rect(field.rect));
            assert!(folder_arrow_end(folder.rect, 20) < field.rect.left());
        });
        harness.run_steps(3);
        let folder = harness.get_by_role_and_label(Role::TreeItem, "A long folder name");
        let node = folder.accesskit_node();
        assert_eq!(node.data().level(), Some(21));
        assert!(node.description().unwrap().contains("Disabled"));
    }

    #[test]
    fn a_tab_is_told_chosen_and_not_checked() {
        let mut ready = false;
        let mut harness = Harness::new_ui(move |ui| {
            if !std::mem::replace(&mut ready, true) {
                crate::theme::apply(ui.ctx(), &crate::settings::Settings::default()).unwrap();
                return;
            }
            tab(ui, "General", true, false);
            tab(ui, "Sound", false, false);
            nav_item(ui, true, "Triggers", None);
        });
        harness.step();
        harness.step();
        for (name, chosen) in [("General", true), ("Sound", false), ("Triggers", true)] {
            let node = harness.get_by_label(name);
            let node = node.accesskit_node();
            assert_eq!(node.role(), Role::Tab, "{name}");
            assert_eq!(node.is_selected(), Some(chosen), "{name}");
            assert_eq!(node.toggled(), None::<Toggled>, "{name}");
        }
    }
}
