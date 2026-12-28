//! The bars of the window: at the top, the session's views, the field
//! that opens the palette and the menu; at the bottom, the sessions as
//! tabs, what the one on screen is doing, and its messages.

use super::*;

/// What is done with a session from its tab's menu.
enum SessionAction {
    Reconnect,
    Disconnect,
    EditProfile(String),
    SaveAsProfile,
    Close,
}

impl App {
    /// The bar at the top: the views at the left, the palette's field in
    /// the middle, the menu at the right.
    pub(super) fn top_bar(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let active = self.active;
        ui.horizontal(|ui| {
            let tab = &mut self.tabs[active];
            // The incoming data is a section of the editor.
            let views = [tr("Game"), tr("Editor"), tr("Layout")];
            let order = [View::Game, View::Editor, View::Layout];
            let shown = match tab.view() {
                View::Data => 1,
                view => order.iter().position(|known| *known == view).unwrap_or(0),
            };
            if let Some(view) = widgets::segmented(ui, &views, shown) {
                tab.set_view(order[view]);
            }
            // Left to right, as the keyboard goes through them.
            self.palette_field(ui, full);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.main_menu(ui)
            });
        });
    }

    /// The field that opens the palette, in the middle of the bar when room
    /// allows, and shrinking between the ends so it never overlaps them.
    fn palette_field(&mut self, ui: &mut Ui, bar: egui::Rect) {
        let Some((left, width)) = palette_placement(bar, ui.cursor().min.x) else {
            return;
        };
        let lead = (left - ui.cursor().min.x).max(0.0);
        if lead > 0.0 {
            ui.add_space(lead);
        }
        let keys = crate::shortcuts::PALETTE.written();
        if widgets::palette_button(ui, width, keys).clicked() {
            self.tabs[self.active].toggle_palette();
        }
    }

    /// The menu of the window: what is not a session's. Everything in it
    /// is in the palette too.
    fn main_menu(&mut self, ui: &mut Ui) {
        let button = widgets::icon_button(ui, widgets::Icon::Menu, tr("Menu"), false);
        crate::widgets::menu_of(&button).show(|ui| {
            widgets::menu_width(ui);
            let new_session = crate::shortcuts::NEW_SESSION.written();
            if widgets::menu_item(ui, tr("New session"), new_session).clicked() {
                self.new_tab(ui.ctx());
                ui.close();
            }
            let settings = crate::shortcuts::SETTINGS.written();
            if widgets::menu_item(ui, tr("Settings"), settings).clicked() {
                self.open_settings(Section::General);
                ui.close();
            }
            if widgets::menu_item(ui, tr("Profiles"), "").clicked() {
                self.open_profiles(None);
                ui.close();
            }
            widgets::menu_separator(ui);
            if widgets::menu_item(ui, tr("Keyboard shortcuts"), "").clicked() {
                self.show_shortcuts = true;
                ui.close();
            }
            if widgets::menu_item(ui, tr("About Muddie"), "").clicked() {
                self.show_about = true;
                ui.close();
            }
        });
    }

    /// The bar at the bottom: one tab per session, the way to open
    /// another, then what the session on screen is up to and its bell.
    pub(super) fn bottom_bar(&mut self, ui: &mut Ui) {
        let mut asked = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::tokens::SPACE_XS;
            // The new-session button and the bell remain in reach however
            // many sessions are open. Only the tabs scroll horizontally.
            let status = (ui.available_width() * 0.3).min(320.0);
            let room = ui.available_width() - 2.0 * theme::size::ICON_BUTTON - status - 20.0;
            egui::ScrollArea::horizontal()
                .id_salt("sessions")
                .min_scrolled_width(0.0)
                .max_width(room.max(0.0))
                .show(ui, |ui| {
                    for index in 0..self.tabs.len() {
                        if let Some(action) = self.session_tab(ui, index) {
                            asked = Some((index, action));
                        }
                    }
                    widgets::reveal_focus(ui);
                });
            let new_session = widgets::sign_button(ui, "+", tr("New session"), false);
            widgets::shortcut_for(&new_session, crate::shortcuts::NEW_SESSION.written());
            if new_session.clicked() {
                self.new_tab(ui.ctx());
            }
            let active = self.active;
            let upgrade = self.upgrade_offered();
            let mut upgrading = None;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                upgrading = messages(ui, &mut self.tabs[active], upgrade.as_ref());
                self.tabs[active].status_line(ui);
            });
            if let Some(yes) = upgrading {
                self.answer_upgrade(yes);
            }
        });
        if let Some((index, action)) = asked {
            self.session_action(ui.ctx(), index, action);
        }
    }

    /// A session's tab: a dot for its connection, its name, the cross
    /// that closes it, and its menu on a right click. Returns what its
    /// menu asked for.
    fn session_tab(&mut self, ui: &mut Ui, index: usize) -> Option<SessionAction> {
        let theme = theme::current();
        let active = index == self.active;
        let tab = &self.tabs[index];
        let (title, (dot, state)) = (tab.title(), tab.status());
        let unread = tab.has_unread() && !active;
        let (connected, profile) = (tab.is_connected(), tab.profile_name().map(str::to_owned));
        let can_disconnect = tab.can_disconnect();
        let fill = if active {
            theme.raised
        } else {
            Color32::TRANSPARENT
        };
        let frame = egui::Frame::new()
            .fill(fill)
            .corner_radius(theme::tokens::corner(theme::tokens::RADIUS_SM))
            .inner_margin(egui::Margin {
                left: 10,
                right: 5,
                top: 3,
                bottom: 3,
            });
        let mut asked = None;
        let shown = frame.show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            widgets::status_dot(ui, dot);
            let name = session_name(ui, &title, &state, active, unread);
            if name.clicked() {
                self.active = index;
            }
            crate::widgets::context_menu_of(&name, |ui| {
                asked = session_menu(ui, (connected, can_disconnect), profile.as_deref())
            });
            let closing = trf("Close {0}", &[&title]);
            if widgets::close_button(ui, &closing, 18.0).clicked() {
                asked = Some(SessionAction::Close);
            }
        });
        if active {
            // A tab can grow when a new session gets its title. Measure in
            // content coordinates so manual scrolling never pulls it back.
            let rect = shown.response.rect;
            let position = (
                index,
                (rect.right() - ui.max_rect().left()).round(),
                ui.clip_rect().width(),
            );
            let key = ui.make_persistent_id("shown session");
            if ui.data(|data| data.get_temp(key)) != Some(position) {
                ui.data_mut(|data| data.insert_temp(key, position));
                ui.scroll_to_rect_animation(rect, None, egui::style::ScrollAnimation::none());
            }
        }
        asked
    }

    /// Does what a session's menu asked for.
    fn session_action(&mut self, ctx: &egui::Context, index: usize, action: SessionAction) {
        match action {
            SessionAction::Reconnect => self.tabs[index].reconnect(ctx),
            SessionAction::Disconnect => self.tabs[index].disconnect(),
            SessionAction::EditProfile(name) => self.edit_profile(&name),
            SessionAction::SaveAsProfile => {
                self.active = index;
                self.ask_save_session();
            }
            SessionAction::Close => self.close_tab(index, ctx),
        }
    }
}

/// A session's name on its tab, said with how it is doing.
fn session_name(
    ui: &mut Ui,
    title: &str,
    state: &str,
    active: bool,
    unread: bool,
) -> egui::Response {
    let theme = theme::current();
    let colour = match (active, unread) {
        (true, _) => theme.text,
        (false, true) => widgets::fresh_colour(),
        (false, false) => theme.text_dim,
    };
    let weight = if active || unread {
        Weight::Medium
    } else {
        Weight::Regular
    };
    let label = RichText::new(title)
        .font(theme::font(weight, 12.5))
        .color(colour);
    let width = (ui.clip_rect().width() - 58.0).clamp(40.0, 250.0);
    let name = ui
        .allocate_ui_with_layout(
            egui::vec2(width, 18.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.add(
                    egui::Label::new(label)
                        .selectable(false)
                        .truncate()
                        .sense(Sense::click()),
                )
            },
        )
        .inner;
    let name = widgets::name_tip(name, state);
    if name.has_focus() {
        widgets::paint_focus_ring(
            ui.painter(),
            name.rect,
            theme::tokens::corner(theme::tokens::RADIUS_XS),
        );
    }
    ui.ctx().accesskit_node_builder(name.id, |node| {
        node.set_role(egui::accesskit::Role::Tab);
        node.set_selected(active);
        node.set_label(format!("{}, {state}", widgets::fresh_said(title, unread)));
    });
    name
}

/// A session's menu: connecting, its profile, and closing it.
fn session_menu(
    ui: &mut Ui,
    (connected, can_disconnect): (bool, bool),
    profile: Option<&str>,
) -> Option<SessionAction> {
    widgets::menu_width(ui);
    let mut asked = None;
    let mut item = |ui: &mut Ui, label: &str, keys: &str, action: SessionAction| {
        if widgets::menu_item(ui, label, keys).clicked() {
            asked = Some(action);
            ui.close();
        }
    };
    let connect = if connected {
        tr("Reconnect")
    } else {
        tr("Connect")
    };
    item(
        ui,
        connect,
        crate::shortcuts::RECONNECT.written(),
        SessionAction::Reconnect,
    );
    if can_disconnect {
        item(ui, tr("Disconnect"), "", SessionAction::Disconnect);
    }
    widgets::menu_separator(ui);
    match profile {
        Some(name) => item(
            ui,
            tr("Edit profile"),
            "",
            SessionAction::EditProfile(name.to_owned()),
        ),
        None => item(ui, tr("Save as profile"), "", SessionAction::SaveAsProfile),
    }
    widgets::menu_separator(ui);
    item(
        ui,
        tr("Close session"),
        crate::shortcuts::CLOSE_SESSION.written(),
        SessionAction::Close,
    );
    asked
}

/// The bell of what the client said in a session, marked while some have
/// not been looked at; pressed, or with its shortcut, the list of them,
/// each with when it was said, to read again or copy, and the plugin
/// offered for the MUD, to turn on there. Opened with the keyboard, the
/// keyboard goes to the first of them.
/// Returns the answer to an upgrade offer, if any.
fn messages(ui: &mut Ui, tab: &mut Tab, upgrade: Option<&(String, String)>) -> Option<bool> {
    let theme = theme::current();
    let (said, unread) = tab.messages();
    let label = match unread {
        0 => tr("Messages").to_owned(),
        count => crate::i18n::trn("Messages, {0} new", "Messages, {0} new", count as u64),
    };
    let bell = widgets::icon_button(ui, widgets::Icon::Bell, &label, false);
    widgets::shortcut_for(&bell, crate::shortcuts::MESSAGES.written());
    if unread > 0 {
        let at = bell.rect.right_top() + egui::vec2(-7.0, 7.0);
        ui.painter().circle_filled(at, 3.5, theme.accent);
    }
    let popup = egui::Popup::default_response_id(&bell);
    let was_open = egui::Popup::is_id_open(ui.ctx(), popup);
    if !tab.overlay_open(ui.ctx())
        && ui.input_mut(|input| crate::shortcuts::MESSAGES.pressed(input))
    {
        egui::Popup::toggle_id(ui.ctx(), popup);
    }
    let mut asked = Asked::default();
    let width = (ui.ctx().content_rect().width() - 32.0).clamp(0.0, 420.0);
    let shown = crate::widgets::menu_of(&bell).width(width).show(|ui| {
        let offered = tab.plugin_offered();
        asked = messages_list(ui, said, (offered.as_ref(), upgrade));
    });
    if shown.is_some() {
        tab.messages_read();
        if !was_open
            && widgets::keyboard_in_use(ui.ctx())
            && let Some(first) = asked.first
        {
            ui.memory_mut(|memory| memory.request_focus(first));
        }
    }
    if asked.clear {
        tab.clear_notices();
    }
    if let Some(text) = asked.copy {
        ui.ctx().copy_text(text);
        tab.say_aside(tr("Copied."));
    }
    if let Some(enable) = asked.offer {
        tab.answer_plugin_offer(enable);
    }
    asked.upgrade
}

/// Something offered, as what it is and what about it, if anything is.
type Offer<'a> = Option<&'a (String, String)>;

/// What was done in the list of messages.
#[derive(Default)]
struct Asked {
    /// What the keyboard goes to as it opens.
    first: Option<egui::Id>,
    clear: bool,
    /// A message to copy.
    copy: Option<String>,
    /// The plugin offered, turned on or declined.
    offer: Option<bool>,
    /// The newer Muddie offered, taken or left for now.
    upgrade: Option<bool>,
}

/// The heading of the list of messages, with the way to clear them when
/// there are `any`.
fn messages_header(ui: &mut Ui, any: bool, asked: &mut Asked) {
    ui.horizontal(|ui| {
        widgets::menu_heading(ui, tr("Messages"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if any {
                asked.clear = widgets::quiet_button(ui, tr("Clear")).clicked();
            }
        });
    });
}

/// One message of the list, a row to reach with Tab or the arrows that
/// Enter or a click copies.
fn message_row(
    ui: &mut Ui,
    (index, message): (usize, &crate::tab::Message),
    copy_hint: &str,
    theme: &theme::Theme,
    asked: &mut Asked,
) {
    let shown = ui.horizontal_top(|ui| {
        let time = RichText::new(&message.time)
            .font(theme::text::code_small())
            .color(theme.text_faint);
        let time = ui.add(egui::Label::new(time).selectable(false));
        let colour = if message.problem {
            theme.danger
        } else {
            theme.text
        };
        let text = ui.add(
            egui::Label::new(RichText::new(&message.text).color(colour))
                .wrap()
                .selectable(false),
        );
        // Read once, as the row.
        for part in [time.id, text.id] {
            (ui.ctx()).accesskit_node_builder(part, |node| node.set_hidden());
        }
    });
    // The row, as one: reached with Tab and the arrows,
    // read whole, and copied with Enter or a click.
    let row = ui.interact(
        shown.response.rect,
        ui.scope_id().with(("message", index)),
        egui::Sense::click(),
    );
    let said = message.text.clone();
    let time = message.time.clone();
    (ui.ctx()).accesskit_node_builder(row.id, |node| {
        node.set_role(egui::accesskit::Role::ListItem);
        node.set_label(said);
        node.set_description(format!("{time}. {copy_hint}"));
    });
    if row.has_focus() {
        widgets::paint_focus_ring(
            ui.painter(),
            row.rect,
            theme::tokens::corner(theme::tokens::RADIUS_XS),
        );
    } else if row.hovered() {
        let stroke = egui::Stroke::new(1.0, theme.border);
        ui.painter().rect_stroke(
            row.rect.expand(2.0),
            theme::tokens::corner(theme::tokens::RADIUS_XS),
            stroke,
            egui::StrokeKind::Outside,
        );
    }
    asked.first.get_or_insert(row.id);
    if row.clicked() {
        asked.copy = Some(message.text.clone());
    }
}

/// A newer Muddie and the plugin offered for the MUD, with their buttons;
/// then the messages, newest first, each one a row to reach with Tab or the
/// arrows that Enter copies; and the way to clear them.
fn messages_list(
    ui: &mut Ui,
    said: &[crate::tab::Message],
    (offered, upgrade): (Offer<'_>, Offer<'_>),
) -> Asked {
    let theme = theme::current();
    let mut asked = Asked::default();
    messages_header(ui, !said.is_empty(), &mut asked);
    if let Some((what, about)) = upgrade {
        let first;
        (asked.upgrade, first) = widgets::offer(ui, (what, about), tr("Bring up to date"), true);
        asked.first = asked.first.or(first);
    }
    if let Some((what, about)) = offered {
        let first;
        (asked.offer, first) = widgets::offer(ui, (what, about), tr("Enable"), true);
        asked.first = asked.first.or(first);
    }
    if said.is_empty() {
        widgets::menu_heading(ui, tr("No messages."));
        return asked;
    }
    let copy_hint = tr("Enter copies it.");
    egui::ScrollArea::vertical()
        .max_height(360.0)
        .show(ui, |ui| {
            widgets::keep_clear_of_bar(ui);
            let list = egui::UiBuilder::new().accessibility_role(egui::accesskit::Role::List);
            ui.scope_builder(list, |ui| {
                for (index, message) in said.iter().rev().take(60).enumerate() {
                    message_row(ui, (index, message), copy_hint, &theme, &mut asked);
                }
            });
        });
    asked
}

/// Computes `(left_x, width)` for the top-bar palette button so it centres
/// when space allows and never overlaps `segmented` (ending at `left_end`)
/// or the right-hand menu button.
fn palette_placement(bar: egui::Rect, left_end: f32) -> Option<(f32, f32)> {
    let menu_room = theme::size::ICON_BUTTON + theme::tokens::SPACE_MD;
    let available_left = left_end + theme::tokens::SPACE_MD;
    let available_right = (bar.max.x - menu_room).max(available_left);
    let free = (available_right - available_left).max(0.0);
    let ideal_width = (bar.width() - 2.0 * 260.0).clamp(180.0, 380.0);
    let width = ideal_width.min(free);
    if width < theme::size::ICON_BUTTON {
        return None;
    }
    let ideal_left = bar.center().x - width / 2.0;
    let left = ideal_left.clamp(
        available_left,
        (available_right - width).max(available_left),
    );
    Some((left, width))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_never_overlaps_segmented_or_menu_at_any_width() {
        let segmented_end = 240.0;
        let menu_room = theme::size::ICON_BUTTON + theme::tokens::SPACE_MD;
        for bar_width in [300.0, 480.0, 640.0, 700.0, 1000.0, 1440.0] {
            let bar = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(bar_width, 36.0));
            if let Some((left, width)) = palette_placement(bar, segmented_end) {
                assert!(
                    left >= segmented_end + theme::tokens::SPACE_MD - 0.01,
                    "overlap with segmented at width {bar_width}: left={left}, segmented_end={segmented_end}"
                );
                assert!(
                    left + width <= bar.max.x - menu_room + 0.01,
                    "overlap with menu at width {bar_width}: right={}, limit={}",
                    left + width,
                    bar.max.x - menu_room
                );
            }
        }
    }
}
