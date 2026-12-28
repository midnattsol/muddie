//! One session: its connection bar, output, panels and input line.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use eframe::egui::{self, CentralPanel, Key, Label, Modifiers, Panel, RichText, TextEdit};
use muddie_core::Line;
use muddie_core::{Command, Config, Event, Session, Target, connect};
use muddie_mapper::{Map, Progress, RoomId, Walk};
use muddie_script::{Action, Engine, Kind, Switches};
use tokio::sync::mpsc::UnboundedSender;

use crate::complete::{self, Completion};
use crate::history::History;
use crate::i18n::{tr, trf, trn};
use crate::logger::SessionLog;
use crate::mapview::{MapAsk, MapView};
use crate::output::{Output, server_job};
use crate::panels::{self, Gauges};
use crate::profile::{Profile, Profiles, address_with_port};
use crate::rules::Rules;
use crate::secrets;
use crate::settings::Settings;
use crate::theme;
use crate::voice::Voice;
use muddie_sound::{self as sound, Msp, Player};

mod ai;
mod automation;
mod client_commands;
mod commands;
mod connection;
mod data;
mod events;
mod input;
mod its_profile;
mod keys;
mod language;
mod layout;
mod layout_view;
mod look;
mod media;
mod messages;
mod mxp;
mod own_plugins;
mod panel_sizes;
mod places;
mod plugin_needs;
mod plugin_settings;
mod plugin_sounds;
mod plugin_sync;
mod plugin_wait;
mod plugins;
mod reader;
mod reviewing;
mod scripts;
mod switching;
#[cfg(test)]
mod tests;
mod unprofiled;
mod view;
mod walking;
mod welcome;

pub use messages::Message;

pub use commands::AppRequest;
pub use view::View;

struct Connection {
    commands: UnboundedSender<Command>,
    events: Receiver<Event>,
    /// What we actually connected with. The profile can change mid-session.
    target: Target,
    character: String,
    encoding: String,
    /// The formatted address is used by both bars on every frame.
    address: String,
    established: bool,
}

/// Active profile settings for this session, paired with the port text as
/// typed so invalid drafts can be rejected with an error instead of silently
/// clobbered.
pub(super) struct SessionProfile {
    pub(super) data: Profile,
    /// Port as typed in the UI; parsed on connect/save.
    pub(super) port: String,
}

impl Default for SessionProfile {
    fn default() -> Self {
        let data = Profile::default();
        let port = data.port.to_string();
        Self { data, port }
    }
}

impl std::ops::Deref for SessionProfile {
    type Target = Profile;

    fn deref(&self) -> &Self::Target {
        &self.data
    }
}

impl std::ops::DerefMut for SessionProfile {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.data
    }
}

impl SessionProfile {
    pub(super) fn adopt(&mut self, profile: &Profile) {
        self.data = profile.clone();
        self.port = profile.port.to_string();
    }

    pub(super) fn parsed_port(&self) -> Option<u16> {
        self.port
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|&port| port != 0)
    }

    fn target(&self) -> Option<Target> {
        Some(Target {
            host: self.host.trim().to_owned(),
            port: self.parsed_port()?,
            tls: self.tls,
            verify_certificate: self.verify_certificate,
        })
    }

    pub(super) fn to_profile(&self, language: &str) -> Option<Profile> {
        let port = self.parsed_port()?;
        let mut profile = self.data.clone();
        profile.host = profile.host.trim().to_owned();
        profile.port = port;
        profile.character = profile.character.trim().to_owned();
        profile.encoding = profile.encoding.trim().to_owned();
        profile.language = language.to_owned();
        Some(profile)
    }

    pub(super) fn clear_profile_extras(&mut self) {
        self.data.session = crate::profile::SessionPrefs::default();
        self.data.plugins_on.clear();
        self.data.plugins_off.clear();
        self.data.plugins_declined.clear();
        self.data.plugins_installed.clear();
    }

    pub(super) fn switch_plugin(&mut self, plugin: &crate::plugins::Plugin, on: bool) {
        plugin.switch(&mut self.data.plugins_on, &mut self.data.plugins_off, on);
    }
}

pub struct Tab {
    /// Stable across tab switches, renames and closing a preceding tab.
    /// Each session owns its text edit and scroll state.
    ui_id: egui::Id,
    /// Connection, character, encoding, plugin switches, and session prefs
    /// for this session (mirrors `Profile` + draft port string).
    config: SessionProfile,
    profiles: Option<Profiles>,
    /// The profile in use, if any.
    profile: Option<String>,
    /// Scripts given on the command line, run after the profile's.
    extra_scripts: Vec<PathBuf>,
    /// Unterminated text waiting to settle before its triggers run.
    pending_partial: Option<(Line, Instant)>,
    /// Unterminated text whose triggers already ran, and whether they let
    /// it show: the line to show, or `None` if they gagged it.
    settled_partial: Option<(String, Option<Line>)>,
    connection: Option<Connection>,
    output: Output,
    input: String,
    input_hidden: bool,
    /// The last the server said asks for a password, though it does not
    /// hide what is typed: what is typed next is kept as secret.
    asks_password: bool,
    /// The command line had the keyboard in the frame before.
    line_focused: bool,
    history: History,
    voice: Voice,
    scripts: Engine,
    gauges: Gauges,
    /// The panels around the output, as they are and as they were saved.
    layout: layout::Layout,
    /// What the panels are doing: what each shows, the one being dragged, where
    /// each is, which tab of a place is shown, the channels, and the layout as
    /// last saved.
    panels: layout::Panels,
    /// The line the triggers were last given, for those that show it in
    /// a panel.
    dispatched: Option<Line>,
    /// What scripts fed as if the MUD had sent it, to be taken.
    fed: Vec<String>,
    /// What triggers cut off lines, to go through them as lines of their
    /// own.
    split_off: Vec<Line>,
    /// Shared with the script engine, which reads and edits it. No borrow
    /// may be held while calling into `scripts`.
    map: Rc<RefCell<Map>>,
    map_view: MapView,
    /// The route being followed, if a walk is under way, and when it last
    /// made progress.
    walk: Option<(Walk, Instant)>,
    /// The map: what the server offered of its own this session, the one
    /// being taken, and whether the user was told the map lost track.
    map_source: walking::MapSource,
    /// What the map changed of itself and is yet to be told, from when the
    /// first of it was: told together a moment later.
    map_told: (Vec<muddie_mapper::Changed>, Option<Instant>),
    /// How a room looks, being chosen, while its dialog is open.
    look: Option<look::Look>,
    /// The area asked to be tidied, while the dialog asks whether to.
    tidy_asked: Option<String>,
    /// The view where the panels are laid out.
    layout_view: layout_view::LayoutView,
    /// Output arrived while the session was not on screen.
    unread: bool,
    /// The settings in force, as of the last change.
    settings: Settings,
    /// The log being written, if logging is on.
    log: Option<SessionLog>,
    sound: Player,
    completion: Completion,
    /// Searching the output: whether the bar is open, and what is searched for.
    find: input::Find,
    /// The user asked to disconnect, so the session must not reconnect.
    user_disconnected: bool,
    /// When to try connecting again after losing the connection, and how
    /// many times in a row that has been tried.
    reconnect_at: Option<Instant>,
    reconnect_attempts: u32,
    /// When something was last sent or received, for keep-alives.
    last_activity: Instant,
    /// The triggers, aliases and keys made in the interface, as saved.
    rules: Rules,
    /// The editor: whether it is open, the rules and the script being edited,
    /// what is chosen and filtered in it, and what it is in the middle of.
    editor: automation::Editor,
    /// The connection window is showing.
    /// A connection has been asked for at least once; until then the
    /// session shows the welcome screen.
    started: bool,
    /// The saved profiles with where each connects, for the welcome
    /// screen; `None` until read, and again after one is saved.
    welcome_profiles: Option<Rc<[(String, String)]>>,
    /// The palette of commands: whether it is open, what is typed in it, what
    /// it lists, and what the last command answered.
    palette: commands::Palette,
    /// The protocols the MUD has offered in this connection, and whether
    /// each is in use.
    protocols: Vec<(String, bool)>,
    /// What the client said, to be read again, and how many of those have not
    /// been looked at.
    messages: messages::Messages,
    /// The session wrote its profile, for the settings to read it again.
    profile_written: bool,
    /// The settings its scripts set since the window last took them, for
    /// the other sessions of the profile.
    settings_set: Vec<(String, String, serde_json::Value)>,
    /// The connection is being closed to be opened again.
    reconnect_wanted: bool,
    /// What the session asked the window to do, for it to take.
    app_request: Option<commands::AppRequest>,
    /// The layout and the rules of sessions without a profile were asked
    /// for, knowing whose they are.
    unprofiled_seen: bool,
    /// Whether the command line's cursor is to go to the end of what was
    /// put in it.
    cursor_to_end: bool,
    /// The output as a read-only text, while the keyboard is in it.
    reader: reader::Reader,
    /// The command line is to take the keyboard.
    focus_line: bool,
    /// What to do first was said to a screen reader on the welcome screen.
    welcomed: bool,
    /// The view of what the MUD sends: what was seen, which is chosen, how it
    /// is filtered, and whether it is kept outside the view.
    data_view: data::DataView,
    /// The session has no saved profile to keep its variables in, so
    /// they are carried from one start of the scripts to the next.
    variables_passing: bool,
    /// The command left in the command line after it was sent, while it
    /// is still untouched; and whether it has yet to be selected.
    kept_input: Option<String>,
    select_input: bool,
    /// The GMCP modules the connection was last told are wanted.
    supports: Vec<String>,
    /// The switches the player's scripts were last run or stopped by.
    scripts_synced: Option<Switches>,
    /// The errors the scripts gave since they were last restarted.
    script_errors: Vec<String>,
    /// How big the panels and the window are, in characters, and what was told
    /// of it.
    sizes: panel_sizes::Sizes,
    /// The address typed on the welcome screen.
    address: String,
    /// The language the MUD is played in, and who said which.
    language: language::GameLanguage,
    /// The plugin being offered for this MUD now.
    plugin_offer: Option<crate::plugins::Plugin>,
    /// The plugins there are, as last looked for.
    plugins: Vec<crate::plugins::Plugin>,
    /// Plugins being downloaded or updated; the flag says it is one being
    /// downloaded, to be switched on when its job ends well.
    plugin_jobs: Vec<(Receiver<crate::plugins::git::Outcome>, bool)>,
    /// Whether the official plugins are being downloaded, and since when
    /// the session waits for them before connecting.
    plugin_download: crate::plugins::official::Download,
    plugin_wait: Option<Instant>,
    /// The wait was given up, so that connecting does not begin it again.
    waited: bool,
    /// The sounds being fetched for the MUD, where it said they are, and those
    /// that could not be had.
    fetching: media::Fetching,
    /// What the MUD named with MXP, and the gauges that follow those values.
    mxp_state: mxp::MxpState,
    login: Login,
    /// Keypad keys pressed since the last frame, by name.
    pub keypad_pressed: Vec<&'static str>,
    /// Sounds of plugins being fetched.
    plugin_sound_jobs: Vec<plugin_sounds::SoundJob>,
    /// What a script asked to put on the clipboard, put there as the
    /// frame runs.
    copying: Option<String>,
    /// Whether the MUD was last told a screen reader reads the session.
    told_screen_reader: bool,
    /// Current recursion depth inside `run_actions`, capped to prevent stack overflow.
    action_depth: usize,
}

/// How far an automatic login has got.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Login {
    Idle,
    /// Waiting for the first prompt, to answer it with the name.
    Name(Instant),
    /// Waiting for the server to hide input, to answer with the password.
    Password(Instant),
}

/// What to do when the window opens.
pub struct Startup {
    /// The configuration folder, if the system has one.
    pub profiles: Option<Profiles>,
    /// Profile to load and connect to right away.
    pub profile: Option<String>,
    /// Where to connect right away when no profile is given.
    pub target: Option<Target>,
    pub speech: bool,
    /// Extra script files to run after the profile's, in order.
    pub scripts: Vec<PathBuf>,
    /// Whether the official plugins are being downloaded.
    pub download: crate::plugins::official::Download,
}

impl Tab {
    pub fn new(
        ctx: &egui::Context,
        startup: Startup,
        settings: &Settings,
        speech: crate::voice::SharedSpeech,
    ) -> Self {
        let mut app = Self::blank(
            startup.profiles,
            startup.scripts,
            startup.download,
            settings,
            speech,
        );
        app.share_layout(settings);
        // Speech first: what is said from here on, connecting included, is
        // heard.
        app.voice.configure(settings);
        if startup.speech {
            app.voice.force_voice();
        }
        match startup.profile {
            Some(name) => {
                if app.select_profile(Some(name)) {
                    app.connect(ctx);
                }
            }
            None => app.load_scripts(),
        }
        if let Some(target) = startup.target {
            app.config.host = target.host;
            app.config.port = target.port.to_string();
            app.config.tls = target.tls;
            app.config.verify_certificate = target.verify_certificate;
            app.connect(ctx);
        }
        app.load_layout();
        app.settings_changed(settings);
        app
    }

    /// A session as it is before anything is opened in it.
    #[expect(
        clippy::too_many_lines,
        reason = "one line for each field of the session"
    )]
    fn blank(
        profiles: Option<Profiles>,
        scripts: Vec<PathBuf>,
        download: crate::plugins::official::Download,
        settings: &Settings,
        speech: crate::voice::SharedSpeech,
    ) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT_SESSION: AtomicU64 = AtomicU64::new(0);
        let map = Rc::new(RefCell::new(Map::in_memory()));
        Self {
            ui_id: egui::Id::unique(("session", NEXT_SESSION.fetch_add(1, Ordering::Relaxed))),
            config: SessionProfile::default(),
            profiles: profiles.clone(),
            profile: None,
            extra_scripts: scripts,
            pending_partial: None,
            settled_partial: None,
            connection: None,
            output: Output::default(),
            input: String::new(),
            input_hidden: false,
            asks_password: false,
            line_focused: false,
            history: History::default(),
            voice: Voice::new(speech),
            scripts: Engine::new(Rc::clone(&map)).expect("failed to start the script runtime"),
            gauges: Gauges::default(),
            layout: layout::Layout::default(),
            panels: layout::Panels::default(),
            dispatched: None,
            fed: Vec::new(),
            split_off: Vec::new(),
            map,
            map_view: MapView::default(),
            walk: None,
            map_source: Default::default(),
            map_told: Default::default(),
            look: None,
            tidy_asked: None,
            layout_view: Default::default(),
            unread: false,
            settings: settings.clone(),
            log: None,
            sound: Player::default(),
            completion: Completion::default(),
            find: input::Find::default(),
            user_disconnected: false,
            reconnect_at: None,
            reconnect_attempts: 0,
            last_activity: Instant::now(),
            rules: Rules::default(),
            editor: automation::Editor::default(),
            started: false,
            welcome_profiles: None,
            palette: commands::Palette::default(),
            protocols: Vec::new(),
            reconnect_wanted: false,
            profile_written: false,
            settings_set: Vec::new(),
            messages: messages::Messages::default(),
            app_request: None,
            unprofiled_seen: false,
            cursor_to_end: false,
            reader: reader::Reader::default(),
            focus_line: false,
            welcomed: false,
            data_view: data::DataView::default(),
            variables_passing: false,
            kept_input: None,
            select_input: false,
            supports: Vec::new(),
            scripts_synced: None,
            script_errors: Vec::new(),
            sizes: panel_sizes::Sizes::default(),
            address: String::new(),
            language: language::GameLanguage::default(),
            plugin_offer: None,
            plugins: crate::plugins::all(profiles.as_ref()),
            plugin_jobs: Vec::new(),
            plugin_download: download,
            plugin_wait: None,
            waited: false,
            fetching: media::Fetching::default(),
            mxp_state: mxp::MxpState::default(),
            login: Login::Idle,
            keypad_pressed: Vec::new(),
            copying: None,
            plugin_sound_jobs: Vec::new(),
            told_screen_reader: false,
            action_depth: 0,
        }
    }

    /// Whether the command palette is currently open.
    pub fn palette_open(&self) -> bool {
        self.palette.open
    }

    #[cfg(test)]
    pub(crate) fn settings_scrollback_for_test(&self) -> usize {
        self.settings.scrollback_lines
    }

    /// Include dialogs requested since the last frame, before egui knows
    /// their modal layer. Their first key belongs to them too.
    pub(crate) fn dialog_open(&self, ctx: &egui::Context) -> bool {
        ctx.memory(|memory| memory.top_modal_layer().is_some())
            || self.look.is_some()
            || self.tidy_asked.is_some()
            || self.editor.gauge_here.is_some()
            || self.editor.code.expanded
    }

    pub(crate) fn overlay_open(&self, ctx: &egui::Context) -> bool {
        self.palette.open || self.dialog_open(ctx)
    }

    /// What the session's tab is called: its profile, else its server.
    pub fn title(&self) -> String {
        match (&self.profile, self.session_host()) {
            (Some(profile), _) => profile.clone(),
            (None, "") => tr("New session").to_owned(),
            (None, host) => host.to_owned(),
        }
    }

    /// Gives the keyboard to the command line, the next time it is drawn.
    pub fn keys_to_the_line(&mut self) {
        self.focus_line = true;
    }

    /// Whether output arrived since the session was last on screen.
    pub fn has_unread(&self) -> bool {
        self.unread
    }

    /// Takes changed settings into account.
    pub fn settings_changed(&mut self, settings: &Settings) {
        self.settings = settings.clone();
        self.output
            .restyle(settings.scrollback_lines, settings.timestamps);
        for (_, content) in &mut self.panels.text {
            content
                .log
                .restyle(settings.scrollback_lines, settings.timestamps);
        }
        for channel in &mut self.panels.channels {
            channel
                .log
                .restyle(settings.scrollback_lines, settings.timestamps);
        }
        self.voice.configure(settings);
        self.tell_shortcuts();
    }

    /// Tells the scripts of Muddie's shortcuts, as their keys are now.
    pub(crate) fn tell_shortcuts(&mut self) {
        (self.scripts).know_shortcuts(
            crate::shortcuts::for_scripts(),
            crate::shortcuts::check_for_scripts,
        );
    }

    /// The keys the scripts chose for Muddie's shortcuts, in the order they
    /// did: the script, the shortcut and its keys.
    pub fn scripted_shortcuts(&self) -> Vec<(String, String, Vec<String>)> {
        self.scripts.shortcuts().1
    }
}

impl Tab {
    /// Runs the session for a frame, on screen or not: events from the
    /// server, timers, and anything waiting on the clock.
    pub fn poll(&mut self, ctx: &egui::Context, on_screen: bool) {
        self.voice.away = !on_screen;
        self.voice.hush_on_ctrl(ctx);
        let lines_before = self.output.total_pushed();
        self.tell_session(self.connection.is_some());
        self.tell_scripts(on_screen && ctx.input(|input| input.focused));
        if self.handle_events() || !self.fed.is_empty() {
            ctx.request_repaint();
        }
        self.take_fed();
        let now = Instant::now();
        self.scripts.tick(now);
        self.run_actions();
        if let Some(text) = self.copying.take() {
            ctx.copy_text(text);
        }
        self.check_walk(ctx);
        self.check_map_imported(ctx);
        self.check_newer_maps(ctx);
        self.tell_map_changes(ctx, now);
        self.check_partial(ctx);
        self.check_timers(ctx);
        self.check_plugin_jobs(ctx);
        self.check_plugin_wait(ctx);
        self.tell_screen_reader();
        if let Some(deadline) = self.scripts.next_deadline() {
            ctx.request_repaint_after(deadline.saturating_duration_since(now));
        }
        self.write_down();
        self.unread = !on_screen && (self.unread || self.output.total_pushed() != lines_before);
    }
}
