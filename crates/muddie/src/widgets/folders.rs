//! A folder in a list: its row, its arrow and the field its name is typed in.

use super::*;

/// Where the arrow of a folder's line ends, given the line and how many
/// folders in it is: a click before it opens or closes the folder.
pub fn folder_arrow_end(line: egui::Rect, depth: usize) -> f32 {
    line_start(line, depth) + 22.0
}

/// The field a folder's name is typed in, over its line, where the name
/// is: in the name's own letters, centred on the line, framed as the other
/// fields are. Check the name after the edit so Enter, the frame and the
/// screen reader agree on the latest text.
pub fn folder_name_field(
    ui: &mut Ui,
    line: egui::Rect,
    depth: usize,
    name: &mut String,
    id: egui::Id,
    check: impl FnOnce(&str) -> Option<String>,
) -> (Response, Option<String>) {
    let theme = theme::current();
    // Clear of the folder drawn before it, with room inside, and short of
    // the count and the switch.
    let left = line_start(line, depth) + 40.0;
    let place = egui::Rect::from_min_max(
        egui::pos2(left, line.center().y - 12.0),
        egui::pos2(
            (line.right() - 70.0).max(left + 14.0),
            line.center().y + 12.0,
        ),
    );
    ui.painter().rect_filled(
        place,
        theme::tokens::corner(theme::tokens::RADIUS_SM),
        theme.surface,
    );
    // As much room above the text as under it: the text on the line's
    // middle, where the name was.
    let font = theme::text::label();
    let tall = ui.fonts_mut(|fonts| fonts.row_height(&font));
    // Inside the frame: a field without one keeps no margin of its own.
    let text = egui::Rect::from_center_size(place.center(), vec2(place.width() - 14.0, tall));
    let mut over = ui.new_child(egui::UiBuilder::new().max_rect(text));
    over.spacing_mut().interact_size.y = 0.0;
    let field = over.add(
        TextEdit::singleline(name)
            .id(id)
            .frame(Frame::NONE)
            .margin(Margin::ZERO)
            .font(font)
            .desired_width(text.width()),
    );
    let problem = check(name.trim());
    ui.ctx().accesskit_node_builder(field.id, |node| {
        node.set_label(crate::i18n::tr("Folder name"));
        if let Some(reason) = &problem {
            node.set_invalid(egui::accesskit::Invalid::True);
            node.set_description(reason.as_str());
        }
    });
    let edge = if problem.is_some() {
        theme.danger
    } else {
        theme.accent
    };
    ui.painter().rect_stroke(
        place,
        theme::tokens::corner(theme::tokens::RADIUS_SM),
        Stroke::new(1.0, edge),
        egui::StrokeKind::Inside,
    );
    if let Some(reason) = &problem {
        field.clone().on_hover_text(reason);
    }
    (field, problem)
}

/// A folder in a list: an arrow that points down when it is open, a folder,
/// its name and how many it holds, `depth` folders in. Selected folders
/// have the same highlight as items in the list. Room is left
/// at the right for its switch.
pub struct FolderRow<'a> {
    pub name: &'a str,
    pub depth: usize,
    pub open: bool,
    pub active: bool,
    pub count: usize,
    pub selected: bool,
    /// As for a [`ListRow`].
    pub key: Option<egui::Id>,
    pub current: bool,
    pub place: Option<(usize, usize)>,
}

impl FolderRow<'_> {
    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme::current();
        let response = list_line(ui, FOLDER_ROW, self.key, self.current);
        // Open or closed, not ticked; chosen; how many it holds, and
        // whether it is off, as it is seen.
        response.widget_info(|| WidgetInfo::labeled(Role::TreeItem, ui.is_enabled(), self.name));
        (ui.ctx()).accesskit_node_builder(response.id, |node| {
            node.set_expanded(self.open);
            node.set_selected(self.selected);
            if let Some(place) = self.place {
                tree_place(node, self.depth, place);
            }
            let mut about: Vec<String> = folded_words(self.open)
                .map(str::to_owned)
                .into_iter()
                .collect();
            about.push(crate::i18n::trn("{0} item", "{0} items", self.count as u64));
            if !self.active {
                about.push(crate::i18n::tr("Disabled").to_owned());
            }
            about.extend(level_words(self.depth));
            node.set_description(about.join(", "));
        });
        let Some(body) = line_body(ui, &response, self.depth, self.selected) else {
            return response;
        };
        let ink = if self.active {
            theme.text_dim
        } else {
            theme.text_faint
        };
        let stroke = Stroke::new(1.4, ink);
        let tip = body.left_center() + vec2(12.0, 0.0);
        let arrow = match self.open {
            true => vec![
                tip + vec2(-4.0, -2.0),
                tip + vec2(0.0, 2.0),
                tip + vec2(4.0, -2.0),
            ],
            false => vec![
                tip + vec2(-2.0, -4.0),
                tip + vec2(2.0, 0.0),
                tip + vec2(-2.0, 4.0),
            ],
        };
        ui.painter().add(egui::Shape::line(arrow, stroke));
        draw_folder(ui.painter(), body.left_center() + vec2(30.0, 0.0), stroke);
        let room = body
            .with_min_x(body.left() + 42.0)
            .with_max_x(body.right() - 80.0);
        let colour = if self.active {
            theme.text
        } else {
            theme.text_dim
        };
        let shown = paint_line(
            ui.painter(),
            room,
            self.name,
            theme::font(Weight::Medium, 13.0),
            colour,
        );
        ui.painter().text(
            body.right_center() - vec2(58.0, 0.0),
            egui::Align2::RIGHT_CENTER,
            self.count.to_string(),
            theme::font(Weight::Regular, 11.5),
            theme.text_faint,
        );
        if shown.is_none() {
            return name_tip(response, self.name);
        }
        response
    }
}
