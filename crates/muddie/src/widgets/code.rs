//! The editor for code: line numbers, a mistake marked, its height and its size kept.

use super::*;

/// How tall a [`code_editor`] is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CodeHeight {
    /// As tall as what it holds and a line more, `fewest` lines at least and
    /// `most` at most: past that it scrolls.
    Auto { fewest: usize, most: usize },
    /// This many points tall, as the one who uses it made it; it scrolls.
    Fixed(f32),
    /// `rows` lines at least, growing with what it holds: for a page of its
    /// own, which scrolls itself.
    Fill(usize),
}

/// An editor of code, coloured as `language` is as it is typed, with the lines
/// numbered and the one being written marked, as tall as `height` says.
/// `mistake` is the line and the message of what keeps the code from
/// running, shown at that line and under the editor. `label` names the
/// editor for screen readers. What it is coloured and laid out as is kept,
/// and made again only when the text, the width or the theme changes.
pub fn code_editor(
    ui: &mut Ui,
    label: &str,
    value: &mut String,
    hint: &str,
    language: Language,
    height: CodeHeight,
    mistake: Option<&(usize, String)>,
) -> Response {
    let response = code_body(ui, label, value, hint, language, height, mistake);
    mistake_line(ui, mistake);
    response
}

/// The editor of [`code_editor`], without what keeps its code from running
/// written under it.
fn code_body(
    ui: &mut Ui,
    label: &str,
    value: &mut String,
    hint: &str,
    language: Language,
    height: CodeHeight,
    mistake: Option<&(usize, String)>,
) -> Response {
    let theme = theme::current();
    let font = theme::text::code();
    let line = code_line(ui);
    let lines = value.split('\n').count();
    // Room for the numbers of as many lines as there are, or will fit.
    let digit = ui.fonts_mut(|fonts| fonts.glyph_width(&theme::text::code_small(), '0'));
    let gutter = (lines + 1).to_string().len().max(2) as f32 * digit + 26.0;
    let id = ui.make_persistent_id(("code editor", label));
    let mut coloured = |ui: &Ui, text: &dyn egui::TextBuffer, wrap_width: f32| {
        cached_layout(
            ui,
            id,
            (language, wrap_width.to_bits()),
            text.as_str(),
            || highlighted(language, text.as_str(), &font, &theme, wrap_width),
        )
    };
    let margin = Margin {
        left: gutter as i8,
        right: 12,
        top: 10,
        bottom: 10,
    };
    let edge = CODE_EDGE;
    // Tab types a tab, as in any editor of code; after Escape, it goes on
    // to what is next instead, the keyboard staying where it was, until
    // something is typed or the keyboard leaves.
    let escaped_id = id.with("escaped");
    let escaped = ui.data(|data| data.get_temp::<bool>(escaped_id)) == Some(true);
    // How many lines are shown, and whether it scrolls past them.
    let (rows, most) = editor_rows(height, lines, line);
    let mut editor = |ui: &mut Ui| {
        let output = TextEdit::multiline(value)
            .id(id)
            .font(font.clone())
            .margin(margin)
            .desired_rows(rows.max(lines + 1))
            .lock_focus(!escaped)
            .desired_width(f32::INFINITY)
            .layouter(&mut coloured)
            .show(ui);
        // Inside what scrolls, so that the numbers scroll with the lines.
        line_numbers(ui, &output, gutter, mistake);
        // While it is empty, an example in its place, where the first line
        // is: on the line numbered 1.
        if value.is_empty() {
            show_example(ui, &output, hint, (&font, &theme), gutter);
        }
        output
    };
    let output = match most {
        // Taller than it is shown: it scrolls, its own height fixed.
        Some(most) if lines + 1 > most || matches!(height, CodeHeight::Fixed(_)) => {
            let shown = most as f32 * line + edge;
            egui::ScrollArea::vertical()
                .id_salt(("code scroll", label))
                .max_height(shown)
                .min_scrolled_height(shown)
                .auto_shrink([false, true])
                .show(ui, editor)
                .inner
        }
        _ => editor(ui),
    };
    let response = output.response.response.clone();
    keep_tab_given_back(ui, &response, escaped_id, escaped);
    name_editor(ui, &response, label, hint);
    response
}

/// How `source` is coloured as `language` is, laid out to `wrap_width`.
fn highlighted(
    language: Language,
    source: &str,
    font: &egui::FontId,
    theme: &theme::Theme,
    wrap_width: f32,
) -> egui::text::LayoutJob {
    let mut job = match language {
        Language::Luau => crate::luau::highlight(source, font, theme),
        Language::Commands => {
            crate::syntax::layout(&crate::syntax::command_tokens(source), font, theme)
        }
    };
    job.wrap.max_width = wrap_width;
    job
}

/// How many lines an editor of `lines` lines is tall, and at most how many
/// it shows before it scrolls, if it does, with lines `line` points tall.
fn editor_rows(height: CodeHeight, lines: usize, line: f32) -> (usize, Option<usize>) {
    match height {
        CodeHeight::Auto { fewest, most } => ((lines + 1).clamp(fewest, most), Some(most)),
        CodeHeight::Fixed(points) => {
            let rows = (((points - CODE_EDGE) / line).floor() as usize).max(1);
            (rows, Some(rows))
        }
        CodeHeight::Fill(rows) => (rows.max(lines + 1), None),
    }
}

/// The example `hint` in an empty editor, where its first line is.
fn show_example(
    ui: &mut Ui,
    output: &egui::text_edit::TextEditOutput,
    hint: &str,
    (font, theme): (&egui::FontId, &theme::Theme),
    gutter: f32,
) {
    let mut job = egui::text::LayoutJob::simple(
        hint.to_owned(),
        font.clone(),
        theme.text_faint,
        output.galley.rect.width().max(1.0),
    );
    job.wrap.max_width = output.response.response.rect.width() - gutter - 12.0;
    let example = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let painter = ui.painter().with_clip_rect(output.response.response.rect);
    painter.galley(output.galley_pos, example, theme.text_faint);
}

/// Keeps whether the editor has given Tab back after Escape, and which
/// editor it is, for the one in it to know.
fn keep_tab_given_back(ui: &mut Ui, response: &Response, escaped_id: egui::Id, escaped: bool) {
    let escape = ui.input(|input| input.key_pressed(egui::Key::Escape));
    let now_escaped = match escaped {
        false if response.lost_focus() && escape => {
            response.request_focus();
            true
        }
        true => response.has_focus() && !response.changed(),
        false => false,
    };
    if now_escaped != escaped {
        ui.data_mut(|data| data.insert_temp(escaped_id, now_escaped));
    }
    // Which editor has given Tab back, kept as an Option so that it can be
    // cleared.
    let freed = escaped_editor_id();
    let known = ui
        .data(|data| data.get_temp::<Option<egui::Id>>(freed))
        .flatten();
    if now_escaped {
        ui.data_mut(|data| data.insert_temp(freed, Some(response.id)));
    } else if known == Some(response.id) {
        ui.data_mut(|data| data.insert_temp::<Option<egui::Id>>(freed, None));
    }
}

/// Tells a screen reader the editor's name, how Tab works in it and its
/// example.
fn name_editor(ui: &Ui, response: &Response, label: &str, hint: &str) {
    let how = crate::i18n::tr(
        "Tab inserts a tab. To move to the next control, press Escape and then Tab.",
    );
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_label(label);
        node.set_description(how);
        node.set_placeholder(hint);
    });
}

/// The editor of code which has the keyboard but has given Tab back,
/// after Escape: the keyboard is in it, but it is not being typed in.
pub fn escaped_editor(ctx: &egui::Context) -> Option<egui::Id> {
    ctx.data(|data| data.get_temp::<Option<egui::Id>>(escaped_editor_id()))
        .flatten()
}

fn escaped_editor_id() -> egui::Id {
    egui::Id::unique("escaped code editor")
}

/// The margin above and below the lines of a [`code_editor`], together.
const CODE_EDGE: f32 = 20.0;
/// How many lines a [`code_editor`] that fits what it holds shows at most,
/// before it scrolls, and how many one made taller can show.
const MOST_LINES: usize = 20;
const TALLEST: usize = 60;

/// How tall a line of code is.
fn code_line(ui: &Ui) -> f32 {
    ui.fonts_mut(|fonts| fonts.row_height(&theme::text::code()))
}

/// Under an editor of code, what keeps its code from running, by its line.
fn mistake_line(ui: &mut Ui, mistake: Option<&(usize, String)>) {
    if let Some((line, message)) = mistake {
        let text = format!("{} {line}: {message}", crate::i18n::tr("Line"));
        let shown = ui.label(
            RichText::new(text)
                .font(theme::text::caption())
                .color(theme::current().danger),
        );
        ui.ctx().accesskit_node_builder(shown.id, |node| {
            node.set_live(egui::accesskit::Live::Assertive);
        });
    }
}

/// How many lines tall `points` is, lines `line` points tall.
fn rows_in(points: f32, line: f32) -> usize {
    (((points - CODE_EDGE) / line).floor() as usize).max(1)
}

/// The height an editor of `lines` lines, `fewest` at least, has of its
/// own, and the size it is given: `height` if it was made that tall.
/// Asks for the frame again when the room under the page changed it.
fn own_size(
    ui: &Ui,
    grip_id: egui::Id,
    (lines, fewest, line): (usize, usize, f32),
    spare: f32,
    height: f32,
) -> (usize, CodeHeight) {
    // Its own height: what it holds, or the room it had and what was left
    // empty under the page, whichever is more.
    let fit = (lines + 1).clamp(fewest, MOST_LINES);
    let had = ui.data(|data| data.get_temp::<usize>(grip_id.with("shown")));
    // Half a point over, so that a page which just fits is not taken for
    // one a line short.
    let room = had.map_or(0, |had| {
        rows_in(had as f32 * line + CODE_EDGE + spare + 0.5, line)
    });
    let own = fit.max(room);
    if had.is_some_and(|had| had != own) && height <= 0.0 {
        ui.ctx()
            .request_discard("an editor of code took the room under it");
    }
    ui.data_mut(|data| data.insert_temp(grip_id.with("shown"), own));
    let size = match height > 0.0 {
        true => CodeHeight::Fixed(height),
        false => CodeHeight::Auto {
            fewest: own,
            most: own.max(MOST_LINES),
        },
    };
    (own, size)
}

/// Makes the editor taller or shorter by what the grip was moved, or
/// gives it back its own height. Says what changed when the keyboard
/// did it.
fn grip_changes(ui: &Ui, grip: &Moved, height: &mut f32, line: f32, shown: f32) -> Option<String> {
    let mut said = None;
    if grip.moved != 0.0 {
        let by = match grip.by_keys {
            true => grip.moved.signum() * line,
            false => grip.moved,
        };
        let lowest = 3.0 * line + CODE_EDGE;
        *height = (shown + by).clamp(lowest, TALLEST as f32 * line + CODE_EDGE);
        if grip.by_keys {
            let count = rows_in(*height, line).to_string();
            said = Some(crate::i18n::trf("{0} lines", &[&count]));
        }
    }
    let home = grip.response.has_focus()
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Home));
    if (grip.response.double_clicked() || home) && *height > 0.0 {
        *height = 0.0;
        said = home.then(|| crate::i18n::tr("Fits its contents").to_owned());
    }
    said
}

/// Tells a screen reader how tall the editor is, and draws the grip.
fn show_grip(ui: &Ui, grip: &Moved, rect: egui::Rect, count: usize) {
    // How tall it is, in words: a number alone, as a value, would be read
    // as a percentage of the most it can be, which means nothing here.
    let words = crate::i18n::trf("{0} lines", &[&count.to_string()]);
    ui.ctx()
        .accesskit_node_builder(grip.response.id, |node| node.set_description(words));
    // A short bar in the middle, which stands out while it can be taken.
    let theme = theme::current();
    let active = grip.response.hovered() || grip.response.dragged() || grip.response.has_focus();
    let colour = match active {
        true => theme.accent,
        false => theme.border,
    };
    let bar = egui::Rect::from_center_size(rect.center(), vec2(36.0, 4.0));
    ui.painter().rect_filled(bar, CornerRadius::same(2), colour);
}

/// A [`code_editor`] which fits what it holds, from `language`'s fewest
/// lines to [`MOST_LINES`], and takes the room `spare` under the page it is
/// on, which is what was left empty the frame before: what it holds is seen
/// at once where there is room for it. Until it is made taller or shorter
/// with the grip under it: dragged, or with the arrow keys once Tab is on
/// it. A double click, or Home, gives it back its own height. `height` is
/// the height it was made, 0 while it is its own. Returns what to say when
/// the keyboard changed it.
#[allow(clippy::too_many_arguments)]
pub fn sizable_code_editor(
    ui: &mut Ui,
    label: &str,
    value: &mut String,
    hint: &str,
    language: Language,
    height: &mut f32,
    spare: f32,
    mistake: Option<&(usize, String)>,
) -> (Response, Option<String>) {
    let fewest = language.fewest_lines();
    let line = code_line(ui);
    let lines = value.split('\n').count();
    let grip_id = ui.make_persistent_id(("code grip", label));
    let (own, size) = own_size(ui, grip_id, (lines, fewest, line), spare, *height);
    let response = code_body(ui, label, value, hint, language, size, mistake);
    let shown_rows = match *height > 0.0 {
        true => rows_in(*height, line),
        false => (lines + 1).clamp(own, own.max(MOST_LINES)),
    };
    let shown = shown_rows as f32 * line + CODE_EDGE;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 12.0), Sense::hover());
    let grip = super::edge(
        ui,
        rect,
        grip_id,
        crate::i18n::tr("Editor height"),
        false,
        true,
    );
    let said = grip_changes(ui, &grip, height, line, shown);
    let count = match *height > 0.0 {
        true => rows_in(*height, line),
        false => shown_rows,
    };
    show_grip(ui, &grip, rect, count);
    mistake_line(ui, mistake);
    (response, said)
}

/// Lays out `text` as `build` says, or gives back how it was laid out the
/// last time, if neither it nor `key` nor the theme changed since: colouring
/// and laying out a long text every frame is what costs most in an editor.
pub fn cached_layout(
    ui: &Ui,
    id: egui::Id,
    key: impl std::hash::Hash,
    text: &str,
    build: impl FnOnce() -> egui::text::LayoutJob,
) -> std::sync::Arc<egui::Galley> {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (text, theme::generation()).hash(&mut hasher);
    key.hash(&mut hasher);
    let wanted = hasher.finish();
    let slot = id.with("laid out");
    let kept = ui.data(|data| data.get_temp::<(u64, std::sync::Arc<egui::Galley>)>(slot));
    if let Some((known, galley)) = kept
        && known == wanted
    {
        return galley;
    }
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(build()));
    ui.data_mut(|data| data.insert_temp(slot, (wanted, galley.clone())));
    galley
}

/// The numbers of the lines in the gutter, the line being written marked,
/// and the line of a mistake in its colour. A line of code can wrap into
/// several rows; only its first is numbered.
fn line_numbers(
    ui: &Ui,
    output: &egui::text_edit::TextEditOutput,
    gutter: f32,
    mistake: Option<&(usize, String)>,
) {
    let theme = theme::current();
    let small = theme::text::code_small();
    let rect = output.response.rect;
    let painter = ui.painter().with_clip_rect(rect);
    let edge = rect.left() + gutter - 12.0;
    painter.vline(
        edge,
        rect.y_range().shrink(1.0),
        Stroke::new(1.0, theme.border),
    );
    let writing = (output.cursor_range)
        .filter(|_| output.response.has_focus())
        .map(|range| output.galley.layout_from_cursor(range.primary).row);
    let (mut number, mut first_row) = (1, true);
    // An empty line has no height of its own: it is as tall as any other.
    let tall = code_line(ui);
    for (index, row) in output.galley.rows.iter().enumerate() {
        let placed = row.rect().translate(output.galley_pos.to_vec2());
        let placed = placed.with_max_y(placed.top() + placed.height().max(tall));
        let current = writing == Some(index);
        if current {
            let band = egui::Rect::from_x_y_ranges(rect.x_range().shrink(1.0), placed.y_range());
            painter.rect_filled(band, 0.0, theme.text.gamma_multiply(0.045));
        }
        if first_row {
            let wrong = mistake.is_some_and(|(line, _)| *line == number);
            let colour = match (wrong, current) {
                (true, _) => theme.danger,
                (false, true) => theme.text_dim,
                (false, false) => theme.text_faint,
            };
            let at = egui::pos2(edge - 9.0, placed.center().y);
            painter.text(
                at,
                egui::Align2::RIGHT_CENTER,
                number.to_string(),
                small.clone(),
                colour,
            );
            if wrong {
                let mark =
                    egui::Rect::from_x_y_ranges(rect.left()..=rect.left() + 3.0, placed.y_range());
                painter.rect_filled(mark, 0.0, theme.danger);
            }
            number += 1;
        }
        first_row = row.ends_with_newline;
    }
}

/// What the editors of code of a page remember: how tall those of commands
/// and of scripts were made (see [`Language::slot`]; 0 fits them to what
/// they hold), and whether one is open larger, over the window.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CodeSizes {
    pub heights: [f32; 2],
    pub expanded: bool,
    /// The room left empty under the page they are on, the frame before.
    pub spare: f32,
}

/// What a [`code_editor`] holds, for its colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    Luau,
    /// The commands a rule sends, a line each.
    Commands,
}

impl Language {
    /// How many lines an editor of it shows at least: a script needs more
    /// room than a few commands.
    pub fn fewest_lines(self) -> usize {
        match self {
            Self::Luau => 8,
            Self::Commands => 3,
        }
    }

    /// Where the height its editors are made is kept, of the two.
    pub fn slot(self) -> usize {
        match self {
            Self::Commands => 0,
            Self::Luau => 1,
        }
    }
}
