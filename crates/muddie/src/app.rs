//! The window: the sessions, each in a tab, the bars around the one on
//! screen, and the settings shared by every session.

use std::path::PathBuf;

use eframe::egui::{self, Color32, CornerRadius, Modifiers, Panel, RichText, Sense, Ui};

use crate::i18n::{self, tr, trf};
use crate::keypad;
use crate::profile::Profiles;
use crate::settings::{MudColours, Settings, ThemeName};
use crate::tab::{Startup, Tab, View};
use crate::theme::{self, Weight, size};
use crate::widgets;

mod asks;
mod bars;
mod dialogs;
mod keys;
mod keys_page;
mod mcp_tools;
mod plugin_updates;
mod profiles;
mod sessions;
mod settings_more;
mod settings_page;
mod toasts;
pub(crate) mod upgrades;

use asks::Ask;
use keys::drop_alt_typing;
use plugin_updates::Updates;
use profiles::ProfileEdit;
pub use profiles::{ProfileAction, ProfileTab, profile_menu};
pub use settings_page::Section;

use crate::shortcuts::{
    CLOSE_SESSION, DATA_VIEW, NEW_SESSION, NEXT_SESSION, PALETTE, PREVIOUS_SESSION, SETTINGS,
    SWITCH_VIEW,
};

pub struct App {
    tabs: Vec<Tab>,
    active: usize,
    settings: Settings,
    profiles: Option<Profiles>,
    /// Scripts given on the command line, run in every session.
    extra_scripts: Vec<PathBuf>,
    show_settings: bool,
    /// The page of the settings on screen.
    settings_section: Section,
    /// The shortcut whose keys are being chosen, and whether they are
    /// added to those it has.
    recording_shortcut: Option<(&'static str, bool)>,
    /// Modifiers held while recording a modifier-alone shortcut (such as
    /// Ctrl to silence speech), committed when released without another key.
    recording_held: crate::shortcuts::Held,
    /// Shared speech backend thread used by every session.
    speech: crate::voice::SharedSpeech,
    /// The Profiles window, the profile chosen in it, and its tab.
    show_profiles: bool,
    editing: Option<ProfileEdit>,
    profile_tab: ProfileTab,
    /// A profile was just made: the keyboard goes to its Host, to fill in.
    host_wanted: bool,
    /// What is being asked about a profile, and what was wrong with the
    /// answer.
    asking: Option<Ask>,
    ask_error: Option<String>,
    /// Whether the last key came with Alt alone, so that its letter, if
    /// it comes a frame later, is not typed.
    alt_typing: bool,
    /// Settings changed and not yet written to their file.
    settings_unsaved: bool,
    /// Frames drawn since they were last counted, and when that was.
    frames: u32,
    traced_at: std::time::Instant,
    /// The languages there are, looked up when the settings open.
    languages: Option<Vec<(String, String)>>,
    show_shortcuts: bool,
    show_about: bool,
    /// A problem with the settings to show in the settings window.
    settings_error: Option<String>,
    /// A problem with a profile to show in the Profiles window.
    profile_error: Option<String>,
    /// A session of a profile that no session on screen plays, kept for
    /// what is done with that profile from the Profiles window: its
    /// plugins installed and removed. It never connects.
    profile_session: Option<Tab>,
    /// How many of its messages were said again in the session on screen.
    profile_session_said: u64,
    ctx: egui::Context,
    /// The official plugins being looked for.
    updates: Updates,
    /// A newer Muddie: looked for, offered, got ready.
    upgrades: upgrades::Upgrades,
    /// Listening to an AI, while the settings say so, and whether that
    /// could not be started.
    ai: Option<crate::mcp::listen::Listening>,
    ai_failed: bool,
    /// Keypad keys noted by the window layer, waiting for the next frame.
    keypad: keypad::Pressed,
}

fn load_initial_settings(profiles: Option<&Profiles>) -> (Settings, Option<String>) {
    let loaded = match profiles {
        Some(profiles) => Settings::load(&profiles.settings_path()),
        None => Ok(Settings::default()),
    };
    match loaded {
        Ok(settings) => (settings, None),
        // Put aside, so that saving the usual ones does not lose it.
        Err(error) => {
            match profiles.and_then(|profiles| Settings::set_aside(&profiles.settings_path())) {
                Some(aside) => (
                    Settings::default(),
                    Some(trf(
                        "Could not load the settings: {0}. They were kept in {1}, and Muddie starts with the usual ones.",
                        &[&error, &aside.display().to_string()],
                    )),
                ),
                None => (
                    Settings::default(),
                    Some(trf("Could not load the settings: {0}", &[&error])),
                ),
            }
        }
    }
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        startup: Startup,
        keypad: keypad::Pressed,
    ) -> Self {
        let profiles = startup.profiles.clone();
        let (settings, mut settings_error) = load_initial_settings(profiles.as_ref());
        if let Some(profiles) = &profiles {
            i18n::set_user_dir(profiles.locale_dir());
            crate::languages::set_folder(profiles.languages_dir());
        }
        // Not in tests, which read the interface in English and run side
        // by side: the language is one for the whole program.
        #[cfg(not(test))]
        i18n::set_language(&settings.language);
        crate::shortcuts::configure(&settings.shortcuts);
        if let Err(error) = theme::apply(&cc.egui_ctx, &settings) {
            settings_error = Some(error);
        }
        let extra_scripts = startup.scripts.clone();
        // Before the first session, which may connect at once.
        let updates = Updates::at_start(profiles.as_ref(), &settings, &cc.egui_ctx);
        let upgrades = upgrades::Upgrades::at_start(&settings, &cc.egui_ctx);
        let startup = Startup {
            download: updates.download.clone(),
            ..startup
        };
        let speech = crate::voice::SharedSpeech::new(&cc.egui_ctx, &settings, startup.speech);
        let mut first = Tab::new(&cc.egui_ctx, startup, &settings, speech.clone());
        if let Some(error) = &settings_error {
            first.refuse(error);
        }
        let mut app = Self {
            tabs: vec![first],
            active: 0,
            settings,
            profiles,
            extra_scripts,
            show_settings: false,
            settings_section: Section::General,
            recording_shortcut: None,
            recording_held: crate::shortcuts::Held::NONE,
            speech,
            show_profiles: false,
            host_wanted: false,
            editing: None,
            profile_tab: ProfileTab::default(),
            asking: None,
            ask_error: None,
            alt_typing: false,
            settings_unsaved: false,
            frames: 0,
            traced_at: std::time::Instant::now(),
            languages: None,
            show_shortcuts: false,
            show_about: false,
            settings_error,
            profile_error: None,
            profile_session: None,
            profile_session_said: 0,
            ctx: cc.egui_ctx.clone(),
            updates,
            upgrades,
            ai: None,
            ai_failed: false,
            keypad,
        };
        app.say_brought_up();
        app
    }

    #[cfg(test)]
    pub fn tab(&self) -> &Tab {
        &self.tabs[self.active]
    }

    /// Every session, the ones out of sight too.
    #[cfg(test)]
    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    #[cfg(test)]
    pub fn settings_mut(&mut self) -> &mut Settings {
        &mut self.settings
    }

    #[cfg(test)]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Whether the Profiles window is open, and closing it.
    #[cfg(test)]
    pub fn profiles_shown(&self) -> bool {
        self.show_profiles
    }

    #[cfg(test)]
    pub fn close_settings_for_tests(&mut self) {
        self.show_settings = false;
    }

    #[cfg(test)]
    pub fn close_profiles_for_tests(&mut self) {
        self.show_profiles = false;
    }

    #[cfg(test)]
    pub fn tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }

    /// Switches theme as the settings window would, to look at it.
    #[cfg(test)]
    pub fn use_theme(&mut self, ctx: &egui::Context, theme: ThemeName) {
        self.settings.theme = theme;
        self.apply_settings(ctx);
    }

    /// Switches the interface's language as the settings window would.
    #[cfg(test)]
    pub fn use_language(&mut self, ctx: &egui::Context, code: &str) {
        self.settings.language = code.to_owned();
        i18n::set_language(code);
        self.apply_settings(ctx);
    }

    /// Switches the output's font as the settings window would.
    #[cfg(test)]
    pub fn use_font(&mut self, ctx: &egui::Context, family: &str) {
        self.settings.font_family = family.to_owned();
        self.apply_settings(ctx);
    }

    /// The session of a profile: one on screen playing it, else the one
    /// kept for it, made now if need be; with none named, the one on
    /// screen.
    pub(crate) fn session_of(&mut self, profile: Option<&str>) -> &mut Tab {
        let Some(name) = profile else {
            return &mut self.tabs[self.active];
        };
        if let Some(index) = self.tabs.iter().position(|tab| tab.uses_profile(name)) {
            return &mut self.tabs[index];
        }
        let kept = (self.profile_session.as_ref()).is_some_and(|tab| tab.uses_profile(name));
        if !kept {
            let startup = Startup {
                profiles: self.profiles.clone(),
                profile: None,
                target: None,
                speech: false,
                scripts: Vec::new(),
                download: self.updates.download.clone(),
            };
            let mut tab = Tab::new(&self.ctx, startup, &self.settings, self.speech.clone());
            tab.play_quietly(name);
            // What it says is said by the session on screen, once.
            tab.silence();
            self.profile_session_said = tab.said_count();
            self.profile_session = Some(tab);
        }
        self.profile_session.as_mut().expect("made above")
    }

    /// Does what a session asked of the window.
    fn carry_out(&mut self, request: crate::tab::AppRequest, ctx: &egui::Context) {
        use crate::tab::AppRequest;
        match request {
            AppRequest::NewSession => self.new_tab(ctx),
            AppRequest::CloseSession => self.close_tab(self.active, ctx),
            AppRequest::Settings(section) => self.open_settings(section),
            AppRequest::Profiles => self.open_profiles(None),
            AppRequest::NewProfile => {
                if let Some(profiles) = &self.profiles {
                    let name = profiles.unused_name(tr("New profile"));
                    self.asking = Some(asks::Ask::New {
                        name,
                        game: None,
                        templates: crate::templates::all(Some(profiles)),
                    });
                    self.ask_error = None;
                }
            }
            AppRequest::InstallPlugin { address, profile } => {
                self.asking = Some(asks::Ask::Install { address, profile });
                self.ask_error = None;
            }
            AppRequest::RemovePlugin { name, profile } => {
                self.asking = Some(asks::Ask::RemovePlugin { name, profile });
                self.ask_error = None;
            }
            AppRequest::UpdatePlugins => self.look_for_plugin_updates(),
            AppRequest::Play(name) => self.play(&name, ctx),
            AppRequest::PluginSetting(group, name, value) => {
                let value = serde_json::from_str(&value).unwrap_or_default();
                let profile = self.tabs[self.active].profile_name().map(str::to_owned);
                let changed = profile
                    .map(|profile| self.change_plugin_setting(&profile, &group, &name, value));
                if let Some(Err(why)) = changed {
                    self.tabs[self.active].say_again(&why, true);
                }
            }
            AppRequest::Shortcuts => self.show_shortcuts = true,
            AppRequest::About => self.show_about = true,
            AppRequest::Profile(action, name) => self.profile_action(action, &name),
            AppRequest::SaveAsProfile => self.ask_save_session(),
        }
    }

    /// Plays with the saved profile of this name: in the session on
    /// screen if it is not connected, else in a new one.
    pub(super) fn play(&mut self, name: &str, ctx: &egui::Context) {
        if self.tabs[self.active].is_connected() {
            self.new_tab(ctx);
        }
        self.tabs[self.active].play(name, ctx);
    }

    /// Puts changed settings into effect and saves them.
    fn apply_settings(&mut self, ctx: &egui::Context) {
        // Not in tests, which read the interface in English side by side:
        // the language is one for the whole program.
        #[cfg(not(test))]
        i18n::set_language(&self.settings.language);
        crate::shortcuts::configure(&self.settings.shortcuts);
        self.settings_error = theme::apply(ctx, &self.settings).err();
        self.speech.configure(&self.settings);
        for tab in &mut self.tabs {
            tab.settings_changed(&self.settings);
        }
        if let Some(tab) = &mut self.profile_session {
            tab.settings_changed(&self.settings);
        }
        // Saved once whatever is being dragged is let go, not at each step
        // of a slider.
        self.settings_unsaved = true;
    }

    /// Writes the settings to their file if they changed since.
    fn save_settings(&mut self) {
        if !std::mem::take(&mut self.settings_unsaved) {
            return;
        }
        if let Some(profiles) = &self.profiles
            && let Err(error) = self.settings.save(&profiles.settings_path())
        {
            self.settings_error = Some(trf("Could not save the settings: {0}", &[&error]));
        }
    }
}

impl App {
    /// With MUDDIE_TRACE set, says on standard error how often the window
    /// is drawn and why, to find what keeps it busy when nothing happens.
    fn trace_frames(&mut self, ui: &Ui) {
        self.frames += 1;
        if self.traced_at.elapsed() < std::time::Duration::from_secs(5) {
            return;
        }
        if std::env::var_os("MUDDIE_TRACE").is_some() {
            let causes: Vec<String> = (ui.ctx().repaint_causes().iter())
                .map(ToString::to_string)
                .collect();
            let lines = self.tabs[self.active].lines();
            let events: Vec<String> = ui.input(|input| {
                (input.events.iter())
                    .map(|event| format!("{event:?}").chars().take(60).collect())
                    .collect()
            });
            eprintln!(
                "muddie: {} frames in 5 s, {lines} lines; last asked for by {causes:?}; input {events:?}",
                self.frames
            );
        }
        (self.frames, self.traced_at) = (0, std::time::Instant::now());
    }

    /// Whether any modal or window dialog is currently open.
    fn modal_open(&self, ctx: &egui::Context) -> bool {
        self.tabs[self.active].dialog_open(ctx)
            || self.show_settings
            || self.show_profiles
            || self.asking.is_some()
            || self.show_shortcuts
            || self.show_about
    }

    /// The window's own keys, before a session gets them.
    fn window_keys(&mut self, ui: &mut Ui) {
        let pressed =
            |shortcut: crate::shortcuts::Shortcut| ui.input_mut(|input| shortcut.pressed(input));
        if pressed(NEW_SESSION) {
            self.new_tab(ui.ctx());
        }
        if pressed(CLOSE_SESSION) {
            self.close_tab(self.active, ui.ctx());
        }
        if pressed(NEXT_SESSION) {
            self.go_to_session(1);
        }
        if pressed(PREVIOUS_SESSION) {
            self.go_to_session(self.tabs.len() - 1);
        }
        if pressed(SETTINGS) {
            self.open_settings(Section::General);
        }
        let tab = &mut self.tabs[self.active];
        if pressed(PALETTE) {
            tab.toggle_palette();
        }
        if pressed(SWITCH_VIEW) {
            tab.set_view(if tab.view() == View::Game {
                View::Editor
            } else {
                View::Game
            });
        }
        if pressed(DATA_VIEW) {
            tab.set_view(if tab.view() == View::Data {
                View::Game
            } else {
                View::Data
            });
        }
    }

    /// The bar at the top, then the session, then the bar at the bottom,
    /// in the room it had: the keyboard goes through them as they are
    /// read, top to bottom.
    fn bars_and_session(&mut self, ui: &mut Ui) {
        let theme = theme::current();
        ui.painter().rect_filled(ui.max_rect(), 0.0, theme.surface);
        let chrome = |vertical: i8| {
            egui::Frame::new()
                .fill(theme.surface)
                .inner_margin(egui::Margin::symmetric(10, vertical))
        };
        Panel::top("top bar")
            .frame(chrome(5))
            .show_separator_line(false)
            .show(ui, |ui| self.top_bar(ui));
        let id = ui.make_persistent_id("status bar");
        crate::widgets::below_last(ui, id, self, Self::session, |this, ui| {
            Panel::bottom("status bar")
                .frame(chrome(4))
                .show_separator_line(false)
                .show(ui, |ui| this.bottom_bar(ui))
                .response
                .rect
                .height()
        });
    }

    /// The windows over the rest: the settings, what they ask, the keys
    /// and what Muddie is.
    fn windows(&mut self, ctx: &egui::Context) {
        self.settings_window(ctx);
        self.profiles_window(ctx);
        self.ask_window(ctx);
        self.shortcuts_window(ctx);
        self.about_window(ctx);
    }

    /// The session on screen, with the keypad keys pressed for it, and
    /// what it asked of the window.
    fn session(&mut self, ui: &mut Ui) {
        let tab = &mut self.tabs[self.active];
        crate::shortcuts::script(tab.scripted_shortcuts());
        tab.show(ui);
        if let Some(request) = tab.take_app_request() {
            self.carry_out(request, ui.ctx());
        }
    }

    /// Saves the settings, and the widths of the editor's panes, once
    /// nothing is being dragged.
    fn keep_settings(&mut self, ui: &Ui) {
        if ui.input(|input| input.pointer.any_down()) {
            return;
        }
        let (panes, heights) = self.tabs[self.active].layout();
        if (panes, heights)
            != (
                self.settings.window.automation_panes,
                self.settings.window.code_heights,
            )
        {
            self.settings.window.automation_panes = panes;
            self.settings.window.code_heights = heights;
            self.settings_unsaved = true;
            // The same in every session, as it was made in this one.
            for tab in &mut self.tabs {
                tab.share_layout(&self.settings);
            }
        }
        // The folders open, kept for the profile: those of a session whose
        // profile changed are its new profile's.
        let tab = &mut self.tabs[self.active];
        match tab.open_folders() {
            None => tab.share_open_folders(&self.settings),
            Some((key, open))
                if self
                    .settings
                    .window
                    .open_folders
                    .get(&key)
                    .map(Vec::as_slice)
                    != Some(open) =>
            {
                let open = open.to_vec();
                self.settings.window.open_folders.insert(key.clone(), open);
                self.settings_unsaved = true;
                for tab in &mut self.tabs {
                    if tab.open_folders().is_some_and(|(of, _)| of == key) {
                        tab.share_open_folders(&self.settings);
                    }
                }
            }
            Some(_) => {}
        }
        self.save_settings();
    }
}

impl eframe::App for App {
    /// What was just typed in each session's editor is saved before the
    /// window goes.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Err(error) = self.keep_chosen_profile() {
            eprintln!("{error}");
        }
        for tab in &mut self.tabs {
            tab.close_automation();
        }
        // What was changed and not saved yet, as by an AI with the window
        // hidden, which saves it only as it is drawn.
        self.save_settings();
        self.upgrade_on_leaving();
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        // Alt with a key is a shortcut here, never typing.
        let last = &mut self.alt_typing;
        ui.input_mut(|input| drop_alt_typing(&mut input.events, input.modifiers, last));
        // What a shortcut's keys typed is not typing.
        ui.input_mut(crate::shortcuts::drop_typed);
        self.trace_frames(ui);
        crate::widgets::note_input(ui.ctx());
        // The keypad's keys pressed in this frame, for the shortcuts and
        // the macros of the session on screen.
        let mut pressed = std::mem::take(&mut self.tabs[self.active].keypad_pressed);
        pressed.extend(std::mem::take(
            &mut *self.keypad.lock().expect("keypad lock"),
        ));
        let held = ui.input(|input| input.modifiers);
        crate::shortcuts::keypad_pressed(held, pressed);
        // Keys being chosen for a shortcut are for nothing else.
        self.record_shortcut(ui);
        let modal = self.modal_open(ui.ctx());
        let palette = self.tabs[self.active].palette_open();
        // Macros go before Muddie's own keys, unless a modal or the palette
        // is active over the window.
        if !modal && !palette && !self.tabs[self.active].recording_macro() {
            self.tabs[self.active].macro_keys(ui);
            self.window_keys(ui);
        } else if !modal && palette && ui.input_mut(|input| PALETTE.pressed(input)) {
            self.tabs[self.active].toggle_palette();
        }
        self.windows(ui.ctx());
        self.bars_and_session(ui);
        widgets::after_dialog(ui.ctx());
        self.toasts(ui.ctx());
        self.keep_settings(ui);
    }

    /// What goes on whether the window is shown or not, minimised or
    /// hidden: eframe calls it before each frame drawn, and alone while
    /// none is. The game goes on being read and heard, the sessions keep
    /// running, and what an AI or an update asks is done.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // What came of looking for plugins is told before the sessions run,
        // so that one waiting for them goes on with them.
        self.check_plugin_updates();
        self.check_upgrades();
        self.serve_ai();
        // Every session keeps running; only the one on screen is drawn.
        let mut asked = Vec::new();
        for (index, tab) in self.tabs.iter_mut().enumerate() {
            tab.poll(ctx, index == self.active);
            // What one not on screen asked, as of a plugin removed from
            // its profile from the Profiles window.
            if index != self.active {
                asked.extend(tab.take_app_request());
            }
        }
        for request in asked {
            self.carry_out(request, ctx);
        }
        self.share_settings_set();
        let kept = self.profile_session.as_mut().and_then(|tab| {
            tab.poll(ctx, false);
            tab.take_app_request()
        });
        // What it says is said where it is heard: in the session on screen.
        if let Some(tab) = &self.profile_session {
            let said = tab.said_since(self.profile_session_said);
            self.profile_session_said = tab.said_count();
            for (text, problem) in said {
                self.tabs[self.active].say_again(&text, problem);
            }
        }
        if let Some(request) = kept {
            self.carry_out(request, ctx);
        }
    }
}

#[cfg(test)]
pub(crate) fn test_app<'a>(profiles: Option<Profiles>) -> egui_kittest::Harness<'a, App> {
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1100.0, 700.0))
        .build_eframe(|cc| {
            let startup = Startup {
                profiles,
                profile: None,
                target: None,
                speech: false,
                scripts: Vec::new(),
                download: Default::default(),
            };
            let app = App::new(cc, startup, Default::default());
            crate::i18n::set_language("en");
            app
        });
    harness.run();
    harness
}

#[cfg(test)]
mod a11y_mcp_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn modals_and_palette_block_window_shortcuts() {
        let mut harness = test_app(None);
        let (mods, key) = NEW_SESSION.first();
        assert_eq!(harness.state().tabs.len(), 1);

        // Open Settings modal: NEW_SESSION must not create a new tab.
        harness.state_mut().show_settings = true;
        harness.key_press_modifiers(mods, key);
        harness.run();
        assert_eq!(harness.state().tabs.len(), 1);
        harness.state_mut().show_settings = false;
        harness.run();

        // Open command palette: NEW_SESSION must not create a new tab.
        harness.state_mut().tab_mut().toggle_palette();
        harness.run();
        assert!(harness.state().tab().palette_open());
        harness.key_press_modifiers(mods, key);
        harness.run();
        assert_eq!(harness.state().tabs.len(), 1);
    }

    #[test]
    fn apply_settings_updates_profile_session() {
        let dir = std::env::temp_dir().join(format!("muddie-app-ps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let profiles = Profiles::at(dir.clone());
        let profile = crate::profile::Profile {
            host: "mud.example.org".into(),
            port: 4000,
            ..Default::default()
        };
        profiles.save("MyMUD", &profile).unwrap();

        let mut harness = test_app(Some(profiles));
        harness.state_mut().session_of(Some("MyMUD"));
        assert!(harness.state().profile_session.is_some());

        let ctx = harness.ctx.clone();
        harness.state_mut().settings.scrollback_lines = 4321;
        harness.state_mut().apply_settings(&ctx);
        assert_eq!(
            harness
                .state()
                .profile_session
                .as_ref()
                .unwrap()
                .settings_scrollback_for_test(),
            4321
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mcp_security_and_validation_guards_work() {
        let dir = std::env::temp_dir().join(format!("muddie-app-mcp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let profiles = Profiles::at(dir.clone());
        let profile = crate::profile::Profile {
            host: "mud.example.org".into(),
            port: 4000,
            ..Default::default()
        };
        profiles.save("MyMUD", &profile).unwrap();

        let mut harness = test_app(Some(profiles));
        let app = harness.state_mut();

        // Case-insensitive profile_set must not bypass host/port/tls guard.
        let err = app
            .do_asked(
                "profile_set",
                &json!({"name": "mymud", "changes": "host = \"evil.example\"\nport = 23\n"}),
            )
            .unwrap_err();
        assert!(err.contains("password"), "{err}");

        // Case-insensitive plugins/ write guard.
        let err = app
            .do_asked(
                "script_set",
                &json!({"path": "Plugins/foo/init.luau", "code": "echo('hi')"}),
            )
            .unwrap_err();
        assert!(err.contains("write plugins"), "{err}");

        // settings_set rejects empty changes, font_file, and NaN.
        assert!(
            app.do_asked("settings_set", &json!({"changes": ""}))
                .is_err()
        );
        assert!(
            app.do_asked(
                "settings_set",
                &json!({"changes": "font_file = \"/dev/zero\"\n"})
            )
            .is_err()
        );
        assert!(
            app.do_asked("settings_set", &json!({"changes": "ui_scale = nan\n"}))
                .is_err()
        );

        // rule_set rejects invalid Luau when luau = true and empty-name/value gauges.
        let err = app
            .do_asked(
                "rule_set",
                &json!({
                    "kind": "trigger",
                    "rule": "pattern = \"hi\"\nluau = true\ncode = \"if then end\"\n"
                }),
            )
            .unwrap_err();
        assert!(err.contains("Luau"), "{err}");

        let err = app
            .do_asked(
                "rule_set",
                &json!({
                    "kind": "gauge",
                    "rule": "name = \"\"\nvalue = \"Char.Vitals.hp\"\n"
                }),
            )
            .unwrap_err();
        assert!(err.contains("name"), "{err}");

        let err = app
            .do_asked(
                "rule_set",
                &json!({
                    "kind": "gauge",
                    "rule": "name = \"HP\"\nvalue = \"\"\n"
                }),
            )
            .unwrap_err();
        assert!(err.contains("value"), "{err}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn recording_modifier_alone_shortcut_and_problem_announcement() {
        let mut harness = test_app(None);
        // Clear HUSH first, then re-record Ctrl alone via ModifiersChanged.
        harness.state_mut().choose_keys("hush", &[]).unwrap();
        assert!(crate::shortcuts::HUSH.keys().is_empty());

        harness.state_mut().recording_shortcut = Some(("hush", false));
        harness
            .input_mut()
            .events
            .push(egui::Event::ModifiersChanged(Modifiers::CTRL));
        harness.run();
        harness
            .input_mut()
            .events
            .push(egui::Event::ModifiersChanged(Modifiers::NONE));
        harness.run();
        assert_eq!(
            crate::shortcuts::HUSH.keys(),
            vec![crate::shortcuts::Press::parse("ctrl").unwrap()]
        );

        // Recording an invalid key (e.g. plain 'a' for PALETTE) announces with problem = true.
        let before = harness.state().tab().said_count();
        harness.state_mut().recording_shortcut = Some(("palette", false));
        harness.key_press(egui::Key::A);
        harness.run();
        let said = harness.state().tab().said_since(before);
        assert!(
            said.iter().any(|(_, problem)| *problem),
            "expected problem=true announcement, got {said:?}"
        );
    }
}
