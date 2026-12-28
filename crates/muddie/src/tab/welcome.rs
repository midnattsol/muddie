//! The welcome screen of a new session: where to connect, typed or among
//! the saved profiles.

use super::*;
use crate::theme::Weight;
use crate::widgets;

/// The last light of the day, low behind everything.
fn sky(ui: &egui::Ui) {
    let theme = theme::current();
    let sky = ui.max_rect();
    let painter = ui.painter().with_clip_rect(sky);
    let strength = if theme.dark { 0.32 } else { 0.3 };
    let reach = egui::vec2(sky.width() * 0.62, sky.height() * 0.75);
    let low = sky.center_bottom() + egui::vec2(0.0, sky.height() * 0.2);
    let left = low - egui::vec2(sky.width() * 0.22, 0.0);
    widgets::glow(
        &painter,
        left,
        reach,
        theme.accent.gamma_multiply(strength * 0.35),
    );
    let right = low + egui::vec2(sky.width() * 0.1, 0.0);
    widgets::glow(
        &painter,
        right,
        reach * 0.8,
        theme.accent.gamma_multiply(strength * 0.5),
    );
}

/// The mark, the name, and the question.
fn heading(ui: &mut egui::Ui, compact: bool) {
    let theme = theme::current();
    ui.vertical_centered(|ui| {
        if !compact {
            widgets::logo(ui, 104.0);
            ui.add_space(6.0);
            let name = RichText::new("Muddie")
                .font(theme::font(Weight::Semibold, 32.0))
                .color(theme.text);
            ui.add(Label::new(name).selectable(false));
            ui.add_space(6.0);
        }
        let question = RichText::new(tr("Where do you want to play?"))
            .font(theme::font(Weight::Regular, 15.0))
            .color(theme.text_dim);
        ui.add(Label::new(question).selectable(false));
    });
}

/// Splits an address as people write them — `host:port`, `host port`, or
/// only the host, with or without `telnet://` — into host and port. The
/// port is the telnet one when none is given.
pub(super) fn parse_address(address: &str) -> Option<(String, String)> {
    let address = address.trim();
    let address = match address.split_once("://") {
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case("telnet") => rest,
        _ => address,
    }
    .trim_end_matches('/');
    // A final group of digits in an IPv6 literal is part of the address.
    // A port can follow a space or a closing bracket.
    // Keep an invalid port as typed so saving and connecting can both
    // explain the problem instead of treating it as part of the host.
    let split = address
        .rsplit_once(':')
        .filter(|(host, _)| !host.contains(':') || host.trim_end().ends_with(']'))
        .or_else(|| address.rsplit_once(char::is_whitespace));
    let (host, port) = split.unwrap_or((address, ""));
    let host = host.trim();
    let port = match port.trim() {
        "" => "23",
        port => port,
    };
    let host = host
        .strip_prefix('[')
        .and_then(|host| host.strip_suffix(']'))
        .unwrap_or(host);
    (!host.is_empty()).then(|| (host.to_owned(), port.to_owned()))
}

impl Tab {
    /// The welcome screen: the name, the field for an address, and the
    /// saved profiles as cards.
    pub(super) fn welcome(&mut self, ui: &mut egui::Ui) {
        // To a screen reader, once, what to do first: there is no seeing
        // it at a glance. It may be found a moment after the window opens.
        if !self.welcomed && self.voice.screen_reader() {
            self.welcomed = true;
            self.voice.say(&trf(
                "Welcome to Muddie. Write the address of a MUD and press Enter to play, or Tab to your profiles. For a game Muddie knows, New profile, in the palette, {0}, sets everything up. Once playing, F1 says the keys.",
                &[crate::shortcuts::PALETTE.written()],
            ));
        }
        let profiles = self.listed_profiles();
        let (mut chosen, mut connect) = (None, false);
        let mut zones = Vec::new();
        let frame = egui::Frame::new().fill(theme::current().surface);
        CentralPanel::default().frame(frame).show(ui, |ui| {
            sky(ui);
            let compact = ui.available_height() < 310.0;
            egui::ScrollArea::vertical()
                .id_salt("welcome")
                .auto_shrink(false)
                .show(ui, |ui| {
                    let width = (ui.available_width() - 32.0).clamp(0.0, 520.0);
                    let margin = ((ui.available_width() - width) / 2.0).max(0.0);
                    let columns = if width < 440.0 { 1 } else { 2 };
                    let rows = profiles.len().div_ceil(columns).min(4) as f32;
                    let height = 290.0
                        + if profiles.is_empty() {
                            0.0
                        } else {
                            60.0 + rows * 78.0
                        };
                    ui.add_space(if compact {
                        4.0
                    } else {
                        ((ui.available_height() - height) * 0.4).max(24.0)
                    });
                    ui.horizontal(|ui| {
                        ui.add_space(margin);
                        ui.vertical(|ui| {
                            ui.set_width(width);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            heading(ui, compact);
                            ui.add_space(if compact { 6.0 } else { 30.0 });
                            // Where F6 goes: where to play, and the
                            // profiles, each from where it starts.
                            let from = ui.cursor().min;
                            let address = ui.make_persistent_id("address");
                            connect = self.address_field(ui);
                            ui.add_space(if compact { 4.0 } else { 14.0 });
                            self.options_row(ui);
                            let till = egui::pos2(from.x + width, ui.cursor().top());
                            zones.push((address, egui::Rect::from_min_max(from, till)));
                            if !profiles.is_empty() {
                                let from = ui.cursor().min;
                                let (picked, first) = self.profile_cards(ui, &profiles, columns);
                                chosen = picked;
                                let till = egui::pos2(from.x + width, ui.cursor().top());
                                if let Some(first) = first {
                                    zones.push((first, egui::Rect::from_min_max(from, till)));
                                }
                            }
                            ui.add_space(24.0);
                        });
                    });
                    if !self.overlay_open(ui.ctx()) {
                        widgets::go_round(ui, &zones);
                        widgets::reveal_focus(ui);
                    }
                });
        });
        let ctx = ui.ctx().clone();
        if let Some(name) = chosen {
            self.play(&name, &ctx);
        } else if connect {
            self.apply_address();
            self.connect(&ctx);
        }
    }

    /// The saved profiles, each with where it leads, read once and kept
    /// until they change.
    pub(crate) fn listed_profiles(&mut self) -> Rc<[(String, String)]> {
        self.welcome_profiles
            .get_or_insert_with(|| {
                let Some(profiles) = &self.profiles else {
                    return Rc::default();
                };
                profiles
                    .names()
                    .into_iter()
                    .map(|name| {
                        let place = profiles
                            .load(&name)
                            .map(|profile| address_with_port(&profile.host, profile.port));
                        (name, place.unwrap_or_default())
                    })
                    .collect()
            })
            .clone()
    }

    /// One field takes the whole address, in a pill with the button that
    /// connects. Returns whether connecting was asked, by the button or
    /// with Enter.
    fn address_field(&mut self, ui: &mut egui::Ui) -> bool {
        let theme = theme::current();
        let id = ui.make_persistent_id("address");
        let focused = ui.memory(|memory| memory.has_focus(id));
        let edge = if focused { theme.accent } else { theme.border };
        let pill = egui::Frame::new()
            .fill(theme.field)
            .stroke(egui::Stroke::new(1.0, edge))
            .corner_radius(egui::CornerRadius::same(26))
            .inner_margin(egui::Margin {
                left: 22,
                right: 7,
                top: 7,
                bottom: 7,
            });
        let mut connect = false;
        pill.show(ui, |ui| {
            let row = egui::vec2(ui.available_width(), 38.0);
            let centred = egui::Layout::left_to_right(egui::Align::Center);
            // The field, then the button at its end: in the order they are
            // read, which is the order the keyboard goes through them.
            ui.allocate_ui_with_layout(row, centred, |ui| {
                let room = (ui.available_width() - 38.0 - ui.spacing().item_spacing.x).max(0.0);
                let field = ui.add(
                    TextEdit::singleline(&mut self.address)
                        .id(id)
                        .frame(egui::Frame::NONE)
                        .hint_text(RichText::new("mud.example.org:4000").color(theme.text_faint))
                        .font(theme::font(Weight::Regular, 16.0))
                        .align(egui::Align2::LEFT_CENTER)
                        .desired_width(room),
                );
                ui.ctx().accesskit_node_builder(field.id, |node| {
                    node.set_label(tr("Address"));
                    node.set_description(tr("Where do you want to play?"));
                });
                // The keyboard is in it while nothing else has it: what is
                // typed first is where to play.
                if ui.memory(|memory| {
                    memory.focused().is_none() && memory.top_modal_layer().is_none()
                }) {
                    field.request_focus();
                }
                let pressed = widgets::go_button(ui, tr("Connect"), 38.0).clicked();
                let entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                connect = pressed || entered;
            });
        });
        connect
    }

    /// Whether to connect securely, and more options, which make the
    /// address a profile: more than an address is a profile's.
    fn options_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 9.0;
            ui.add_space(12.0);
            let switch = widgets::switch(ui, &mut self.config.tls, tr("TLS encryption"));
            let label = RichText::new(tr("TLS encryption"))
                .font(theme::font(Weight::Regular, 13.0))
                .color(theme::current().text_dim);
            let words = ui.add(Label::new(label).selectable(false));
            widgets::named_by(ui, &switch, &words, tr("TLS encryption"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(4.0);
                if widgets::quiet_button(ui, tr("More options")).clicked() {
                    self.apply_address();
                    self.app_request = Some(AppRequest::SaveAsProfile);
                }
            });
        });
    }

    /// The saved profiles, one or two to a row, each with its menu on a right
    /// click. Returns the one chosen to play with, and the first, where F6
    /// takes the keyboard.
    fn profile_cards(
        &mut self,
        ui: &mut egui::Ui,
        profiles: &[(String, String)],
        columns: usize,
    ) -> (Option<String>, Option<egui::Id>) {
        ui.add_space(38.0);
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            widgets::caption(ui, tr("Your profiles"));
        });
        ui.add_space(10.0);
        let gap = 10.0;
        let card = (ui.available_width() + gap) / columns as f32 - gap;
        let (mut chosen, mut first) = (None, None);
        for pair in profiles.chunks(columns) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (name, place) in pair {
                    let pressed = widgets::profile_card(ui, card, name, place);
                    first.get_or_insert(pressed.id);
                    if pressed.clicked() {
                        chosen = Some(name.clone());
                    }
                    // What can be done with it, as anywhere else.
                    crate::widgets::context_menu_of(&pressed, |ui| {
                        if let Some(action) = crate::app::profile_menu(ui) {
                            self.app_request = Some(AppRequest::Profile(action, name.clone()));
                        }
                    });
                }
            });
            ui.add_space(gap);
        }
        (chosen, first)
    }

    /// Takes the host and port from the address typed on the welcome
    /// screen. Clearing the field also discards a previously tried host.
    pub(super) fn apply_address(&mut self) {
        let (host, port) =
            parse_address(&self.address).unwrap_or_else(|| (String::new(), "23".into()));
        self.config.host = host;
        self.config.port = port;
    }
}

#[cfg(test)]
mod tests {
    use super::parse_address;

    #[test]
    fn addresses_are_read_as_people_write_them() {
        let parsed = |address| parse_address(address).map(|(host, port)| format!("{host} {port}"));
        assert_eq!(
            parsed("mud.example.org:4000").unwrap(),
            "mud.example.org 4000"
        );
        assert_eq!(
            parsed("  mud.example.org   4000 ").unwrap(),
            "mud.example.org 4000"
        );
        assert_eq!(
            parsed("telnet://mud.example.org:4000/").unwrap(),
            "mud.example.org 4000"
        );
        assert_eq!(parsed("mud.example.org").unwrap(), "mud.example.org 23");
        assert_eq!(parsed("mud.example.org:").unwrap(), "mud.example.org 23");
        assert_eq!(
            parsed("mud.example.org : 4000").as_deref(),
            Some("mud.example.org 4000")
        );
        assert_eq!(
            parsed("mud.example.org bad").as_deref(),
            Some("mud.example.org bad")
        );
        assert_eq!(parsed("[::1]:").as_deref(), Some("::1 23"));
        assert_eq!(parsed("   "), None);
        assert_eq!(parsed("telnet://"), None);
        assert_eq!(parsed("::1").as_deref(), Some("::1 23"));
        assert_eq!(
            parsed("2001:db8::23 4000").as_deref(),
            Some("2001:db8::23 4000")
        );
        assert_eq!(parsed("TELNET://[::1]:4000/").as_deref(), Some("::1 4000"));
        let shown = super::address_with_port("2001:db8::1", 4000);
        assert_eq!(parsed(&shown).as_deref(), Some("2001:db8::1 4000"));
    }
}
