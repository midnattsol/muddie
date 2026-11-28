//! What the scripts have registered: their rules, keys, timers and data
//! handlers, and what they remember.

use super::*;
use crate::gauges::{Levels, Shown};

/// A trigger's or an alias's pattern: checked when it is made, and
/// compiled the first time it is tried on a line. Most triggers are seldom
/// tried, as the set of all their patterns says which may match, and one
/// compiled, with `\w`, every letter of every language, holds some 100 KB.
pub(crate) struct Pattern {
    source: String,
    compiled: std::cell::OnceCell<Option<Regex>>,
}

impl Pattern {
    /// The pattern, if it is one; else what is wrong with it, as the
    /// regex crate says it.
    pub(crate) fn new(source: &str) -> Result<Self, String> {
        if regex_syntax::Parser::new().parse(source).is_err() {
            let wrong = Regex::new(source).err().map(|error| error.to_string());
            return Err(wrong.unwrap_or_else(|| "not a pattern".to_owned()));
        }
        Ok(Self {
            source: source.to_owned(),
            compiled: std::cell::OnceCell::new(),
        })
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.source
    }

    /// Whether it was compiled yet.
    #[cfg(test)]
    pub(crate) fn is_compiled(&self) -> bool {
        self.compiled.get().is_some()
    }

    /// The pattern compiled, the first time it is asked for; None if it
    /// cannot be, too big as it is.
    pub(crate) fn regex(&self) -> Option<&Regex> {
        self.compiled
            .get_or_init(|| Regex::new(&self.source).ok())
            .as_ref()
    }
}

pub(super) struct Matcher {
    pub(crate) id: u64,
    /// The script that made it, which takes it away when run again.
    pub(crate) owner: String,
    pub(crate) pattern: Pattern,
    pub(crate) callback: Function,
    /// What it is switched on and off by.
    pub(crate) belongs: Belongs,
    /// Removed after firing once.
    pub(crate) once: bool,
    /// Tried on prompts alone, or on all but prompts; on both, if neither.
    pub(crate) prompt: Option<bool>,
}

pub(super) enum MacroAction {
    Command(String),
    Function(Function),
}

/// What a script sets that outlives the call, to be undone when it stops.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Set {
    /// A panel's text, by its name (`panels.set`).
    Panel(String),
    /// A channel's tab, by its name (`channels.say`).
    Channel(String),
}

impl State {
    /// Notes that the script running wrote to `what`.
    pub(crate) fn set(&mut self, what: Set) {
        let owner = self.owner.clone();
        if !(self.set_by.iter()).any(|(known, by)| *known == what && *by == owner) {
            self.set_by.push((what, owner));
        }
    }

    /// What `key` does now: of the scripts that bound it, the last to do
    /// so that has one on; bound several times by one, as in the editor's
    /// order, the first of them that is on.
    pub(crate) fn macro_of(&self, key: &str) -> Option<&Macro> {
        let bound = self.macros.get(&crate::key_name(key));
        let on: Vec<&Macro> = (bound.into_iter().flatten())
            .filter(|made| !self.paused.contains(&made.id))
            .filter(|made| self.switches.active(Kind::Macro, &made.belongs))
            .collect();
        let last = on.last()?.owner.clone();
        on.into_iter().find(|made| made.owner == last)
    }

    /// Whether the game is read aloud now.
    pub(crate) fn reading(&self) -> bool {
        self.game_aloud.now().copied().unwrap_or(!self.player_quiet)
    }
}

/// What a key does, for whom: the script that bound it, and what it is
/// switched by. A key can be bound several times, to do one thing while
/// one is on and another while another is: the first on does.
pub(super) struct Macro {
    pub(crate) id: u64,
    pub(crate) owner: String,
    pub(crate) belongs: Belongs,
    pub(crate) action: MacroAction,
}

pub(super) struct Timer {
    pub(crate) id: u64,
    pub(crate) owner: String,
    /// What it is switched by; it lets its turn pass while it is off.
    pub(crate) belongs: Belongs,
    pub(crate) due: Instant,
    /// `Some` for repeating timers.
    pub(crate) period: Option<Duration>,
    pub(crate) callback: Function,
}

/// A callback for GMCP or MSDP data.
pub(super) struct DataHandler {
    pub(crate) id: u64,
    pub(crate) owner: String,
    /// Key of the data it wants, as produced for the data store. For GMCP it
    /// also matches packages under it.
    pub(crate) key: String,
    pub(crate) callback: Function,
    /// What it is switched by: it is told nothing while it is off.
    pub(crate) belongs: Belongs,
    /// Of a gauge, the levels it is told at; at every change, if none.
    pub(crate) levels: Option<Levels>,
}

/// Who is told something: its id, the script that made it, and what is
/// called.
pub(crate) type Listener = (u64, String, Function);

impl DataHandler {
    pub(crate) fn listener(&self) -> Listener {
        (self.id, self.owner.clone(), self.callback.clone())
    }

    /// Whether it is told what comes: switched as a trigger is, by its
    /// place, the folders above it and its tags.
    pub(crate) fn on(&self, switches: &Switches) -> bool {
        switches.active(Kind::Trigger, &self.belongs)
    }
}

/// Something a script offers to do with the map, which the user chooses
/// from the map's menu or the palette.
pub(super) struct MapAction {
    pub(crate) id: u64,
    pub(crate) owner: String,
    /// What the user chooses it by, by language code (see `tr`).
    pub(crate) label: Vec<(String, String)>,
    /// For one that switches something on or off, whether it is on.
    pub(crate) checked: Option<bool>,
    pub(crate) callback: Function,
    /// Offered in the map's menu too, not only in the palette.
    pub(crate) on_map: bool,
}

/// A function a script gave to be called once the client knows something
/// it went to find out.
pub(super) struct Awaited {
    pub(crate) id: u64,
    pub(crate) owner: String,
    pub(crate) callback: Function,
}

/// Store key of a client event; like [`msdp_key`], it cannot collide with
/// a GMCP package.
pub(super) fn event_key(name: &str) -> String {
    format!("event {}", name.to_lowercase())
}

/// Store key of an MSDP variable. The space cannot occur in a GMCP package
/// name, so the two kinds never collide.
pub(super) fn msdp_key(variable: &str) -> String {
    format!("msdp {}", variable.to_lowercase())
}

/// The key handlers of a variable of `vars` are kept under: its name as it
/// is written, for variables are told apart by case.
pub(super) fn var_key(name: &str) -> String {
    format!("var {name}")
}

/// What the key of who listens to a gauge starts with: its name follows,
/// or nothing, for all. The space cannot occur in a GMCP package name.
pub(super) const GAUGES: &str = "gauge ";

/// The same, of who listens to a channel.
pub(super) const CHANNELS: &str = "channel ";

/// Store key of what a script says to others.
pub(super) fn emit_key(name: &str) -> String {
    format!("emit {name}")
}

/// What scripts are told of the session, as the frontend knows it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Session {
    pub connected: bool,
    pub host: String,
    /// The profile in use, if any.
    pub profile: Option<String>,
}

/// State shared between the engine and the functions scripts call.
#[derive(Default)]
pub(super) struct State {
    pub(crate) last_id: u64,
    /// What is switched off by itself, of what scripts made.
    pub(crate) paused: std::collections::HashSet<u64>,
    /// The script whose code is running: what it makes is its own, to
    /// be taken away when that script alone is run again.
    pub(crate) owner: String,
    /// How many characters fit across and down each panel that shows a
    /// drawing, by its name in lower case.
    pub(crate) panel_sizes: HashMap<String, (u32, u32)>,
    pub(crate) triggers: Vec<Matcher>,
    /// What waits for a line, which is no trigger: it comes and goes with
    /// each, and is in no set.
    pub(crate) waiting: Vec<Matcher>,
    /// The triggers' patterns in one set, to find in one pass which may
    /// match a line.
    pub(crate) trigger_set: TriggerSet,
    pub(crate) aliases: Vec<Matcher>,
    pub(crate) timers: Vec<Timer>,
    pub(crate) data_handlers: Vec<DataHandler>,
    /// What the scripts offer to do with the map, in the order offered.
    pub(crate) map_actions: Vec<MapAction>,
    /// What the scripts wait to be told, by the id the client answers.
    pub(crate) awaited: Vec<Awaited>,
    /// The GMCP modules each script asked for, as `(owner, "Name version")`.
    pub(crate) supports: Vec<(String, String)>,
    /// The MSDP variables each script asked to be told of, as
    /// `(owner, variable)`.
    pub(crate) reports: Vec<(String, String)>,
    /// Data last received per GMCP package or MSDP variable.
    pub(crate) data: HashMap<String, Value>,
    /// The GMCP packages that send only what changed, as `(owner, key)`:
    /// what comes is merged into what was kept.
    pub(crate) merged: Vec<(String, String)>,
    /// The server's MSSP status, as `(name, value)` pairs.
    pub(crate) mssp: Vec<(String, String)>,
    /// A screen reader is reading the client: for `session.reader`.
    pub(crate) screen_reader: bool,
    /// What scripts are told of the session.
    pub(crate) session: Session,
    pub(crate) actions: Vec<Action>,
    /// What scripts set of the map, each its own.
    pub(crate) map_settings: MapSettings,
    /// The panels and channels scripts wrote to, each with every script
    /// that did: what none of those left writes to any more goes.
    pub(crate) set_by: Vec<(Set, String)>,
    /// The line whose triggers are running, or that ran last.
    pub(crate) looked: Looked,
    /// Words to offer when completing, by name, each script its own, in
    /// the order the names were first given.
    pub(crate) completions: crate::layers::Named<Vec<String>>,
    /// The gauges there are.
    pub(crate) gauges: Vec<Shown>,
    /// Those changed since who listens was last told, each by what it is
    /// told apart by, with what it was.
    pub(crate) gauges_changed: Vec<(String, Shown)>,
    /// What each key does, by its normalised name.
    pub(crate) macros: HashMap<String, Vec<Macro>>,
    /// Values kept between sessions, and the file they are saved in.
    pub(crate) memory: serde_json::Map<String, serde_json::Value>,
    pub(crate) memory_file: Option<PathBuf>,
    /// The variables changed since their handlers were last told, in the
    /// order they changed.
    pub(crate) vars_changed: Vec<String>,
    /// What was said on channels since who listens was last told, as
    /// `(channel, text)`.
    pub(crate) said: Vec<(String, String)>,
    /// The channels there are, as they were first named.
    pub(crate) channels: Vec<String>,
    /// What scripts said to others, since who listens was last told.
    pub(crate) emitted: Vec<(String, Value)>,
    /// The sounds scripts played that are playing.
    pub(crate) sounds: std::collections::HashSet<u64>,
    /// The last lines of the game, the newest last.
    pub(crate) seen: std::collections::VecDeque<String>,
    /// What is typed in the command line, if it may be told.
    pub(crate) input: Option<String>,
    /// Whether the player has the session in front; not known at first.
    pub(crate) focused: Option<bool>,
    /// Who listens to what is sent is being told of it.
    pub(crate) passing: bool,
    /// How deep in script code the engine is: handlers of variables are
    /// told when it comes out, so a script sees all its changes made.
    pub(crate) running: u32,
    /// Whether handlers of variables are being told now.
    pub(crate) telling: bool,
    /// What is switched off for the session.
    pub(crate) switches: Switches,
    /// The modules asked for or the switches changed since the frontend
    /// last asked.
    pub(crate) changed: bool,
    /// The scripts there are, as the frontend tells: to list them and
    /// their tags, as it is the frontend that runs them.
    pub(crate) scripts: Vec<Belongs>,
    /// Set by `session.separator`, each script its own: `None` turns
    /// command splitting off; none set is the usual `;`.
    pub(crate) separator: crate::layers::Layers<Option<String>>,
    /// How loud each group of sounds is, as scripts set it, by group.
    pub(crate) group_volumes: crate::layers::Named<f32>,
    /// The room the player was last known to be in, to tell when it changes.
    pub(crate) room_now: Option<muddie_mapper::RoomId>,
    /// What Muddie last put on the clipboard: a script, or the player with
    /// the review keys.
    pub(crate) copied: Option<String>,
    /// Whether the game is read aloud: as scripts set it, each its own,
    /// else as the player did.
    pub(crate) game_aloud: crate::layers::Layers<bool>,
    pub(crate) player_quiet: bool,
    /// The client's shortcuts, as it tells of them, and how to read the
    /// keys a script gives them.
    pub(crate) known_shortcuts: Vec<crate::api::KnownShortcut>,
    pub(crate) check_shortcut: Option<crate::api::CheckKeys>,
    /// The keys scripts chose for shortcuts, in the order they did: the
    /// script, the shortcut and its keys, none for none.
    pub(crate) shortcuts: Vec<(String, String, Vec<String>)>,
    /// How many times what scripts chose of the shortcuts changed.
    pub(crate) shortcuts_changed: u64,
    /// The settings the scripts running declared.
    pub(crate) declared_settings: Vec<crate::settings::Declared>,
    /// What each plugin keeps, its settings as chosen and its store, by
    /// plugin, and the file they are saved in.
    pub(crate) plugin_data: serde_json::Map<String, serde_json::Value>,
    pub(crate) plugin_file: Option<PathBuf>,
    /// The secrets declared, as they are now, by group and name; and where
    /// the frontend keeps them.
    pub(crate) secrets: HashMap<String, String>,
    pub(crate) secret_keeper: Option<Rc<dyn crate::secrets::Secrets>>,
    /// The settings changed since their handlers were last told.
    pub(crate) settings_changed: Vec<(String, String)>,
    /// Where each script is, as the frontend tells: its place among the
    /// scripts, and the plugin it is of, if any; by its owner.
    pub(crate) script_places: HashMap<String, (String, Option<String>)>,
    /// Folders `require` looks in: those scripts were loaded from.
    pub(crate) module_dirs: Vec<PathBuf>,
    /// The code of what is run, to say more of its mistakes.
    pub(crate) sources: crate::explain::Sources,
    /// The modules with no file, by where each would be.
    pub(crate) offered: HashMap<String, String>,
    /// What each required module returned, by where it is.
    /// The modules loaded, by path: the code each was loaded from, and
    /// what it gave; one whose code changed is loaded again.
    pub(crate) modules: HashMap<String, (String, Value)>,
    /// Modules being loaded, to refuse circular requires.
    pub(crate) loading: Vec<String>,
    /// When the script currently running must be stopped.
    pub(crate) deadline: Option<Instant>,
    /// Whether a script was stopped for running too long since this was
    /// last looked at.
    pub(crate) overran: bool,
}

/// A match captured before its callback runs, so callbacks are free to add
/// or remove triggers while a line is being dispatched.
pub(super) struct Hit {
    pub(crate) id: u64,
    pub(crate) owner: String,
    pub(crate) once: bool,
    /// Byte range of the whole match.
    pub(crate) range: (usize, usize),
    pub(crate) callback: Function,
    pub(crate) groups: Vec<Option<String>>,
    pub(crate) named: Vec<(String, String)>,
}

/// The triggers' patterns in one set. With many patterns it takes a moment
/// to make, so it is made on a thread of its own; until it is, the set
/// before says for the patterns it had, and the others are tried each,
/// with the same result.
#[derive(Default)]
pub(crate) struct TriggerSet {
    /// The triggers it was last asked for.
    pub(crate) ids: Vec<u64>,
    /// The set there is, and the patterns it was made of; None if they
    /// could not be put in one, or until it is made.
    pub(crate) set: Option<regex::RegexSet>,
    pub(crate) patterns: Vec<String>,
    /// Where each trigger's pattern is in the set; None for one not in it.
    pub(crate) places: Vec<Option<usize>>,
    /// The set being made of the triggers' patterns, as they now are.
    pub(crate) making: Option<std::sync::mpsc::Receiver<(Vec<String>, Option<regex::RegexSet>)>>,
}

impl DataHandler {
    pub(super) fn covers(&self, key: &str) -> bool {
        match key.strip_prefix(self.key.as_str()) {
            Some(rest) => rest.is_empty() || rest.starts_with('.'),
            None => false,
        }
    }
}

impl State {
    /// Sets a variable, or forgets it given none, the one way it is done,
    /// by a script or the editor: if that changes it, it is saved, and
    /// its handlers are to be told; set to what it was, nothing happens.
    pub(super) fn set_var(
        &mut self,
        name: &str,
        value: Option<serde_json::Value>,
    ) -> Result<(), String> {
        if self.memory.get(name) == value.as_ref() {
            return Ok(());
        }
        match value {
            Some(value) => drop(self.memory.insert(name.to_owned(), value)),
            None => drop(self.memory.remove(name)),
        }
        self.var_changed(name);
        self.save_memory()
    }

    /// Notes that a variable changed, for its handlers to be told.
    pub(super) fn var_changed(&mut self, name: &str) {
        if !self.vars_changed.iter().any(|known| known == name) {
            self.vars_changed.push(name.to_owned());
        }
    }

    /// Notes a channel there is.
    pub(super) fn channel_open(&mut self, name: &str) {
        let known = |known: &String| known.to_lowercase() == name.trim().to_lowercase();
        if !self.channels.iter().any(known) {
            self.channels.push(name.trim().to_owned());
        }
    }

    pub(super) fn channel_closed(&mut self, name: &str) {
        let name = name.trim().to_lowercase();
        self.channels.retain(|known| known.to_lowercase() != name);
    }

    /// Notes what was said on a channel, for who listens to it. The same
    /// twice in one round of actions is one message, which two scripts
    /// made of the same of the MUD's.
    pub(super) fn channel_said(&mut self, name: &str, text: &str) {
        let same = |action: &Action| match action {
            Action::Channel {
                name: channel,
                text: Some(said),
                ..
            } => channel.trim().to_lowercase() == name.trim().to_lowercase() && said == text,
            _ => false,
        };
        if !self.actions.iter().any(same) {
            let mut lines = Vec::new();
            let mut assembler = muddie_core::ansi::Assembler::new();
            assembler.feed(text, &mut lines);
            lines.extend(assembler.take_partial());
            let lines: Vec<String> = lines.iter().map(Line::text).collect();
            (self.said).push((name.trim().to_owned(), lines.join("\n")));
        }
    }

    /// Who listens to the channel of this name, in lower case, or to all.
    pub(super) fn listeners_to_channel(&self, name: &str) -> Vec<Listener> {
        let listens = |handler: &&DataHandler| {
            let of = handler.key.strip_prefix(CHANNELS);
            of.is_some_and(|of| of.is_empty() || of == name)
        };
        (self.data_handlers.iter())
            .filter(listens)
            .filter(|handler| !self.paused.contains(&handler.id) && handler.on(&self.switches))
            .map(DataHandler::listener)
            .collect()
    }

    /// Who is told what comes under `key`.
    pub(super) fn listeners(&self, key: &str) -> Vec<Listener> {
        (self.data_handlers.iter())
            .filter(|handler| handler.covers(key) && handler.on(&self.switches))
            .filter(|handler| !self.paused.contains(&handler.id))
            .map(DataHandler::listener)
            .collect()
    }

    pub(super) fn next_id(&mut self) -> u64 {
        self.last_id += 1;
        self.last_id
    }

    /// Writes the remembered values to their file, if they have one.
    pub(super) fn save_memory(&self) -> Result<(), String> {
        let Some(file) = &self.memory_file else {
            return Ok(());
        };
        // Written to a temporary file first, so a crash cannot leave the
        // real one half written.
        let text = serde_json::to_string_pretty(&self.memory).map_err(|error| error.to_string())?;
        // Its own, as another Muddie open may be writing the same file.
        let temporary = file.with_extension(format!("json.{}.tmp", std::process::id()));
        std::fs::write(&temporary, text)
            .and_then(|()| std::fs::rename(&temporary, file))
            .map_err(|error| format!("could not save {}: {error}", file.display()))
    }

    /// `text` with each `$name` that is a remembered value replaced by
    /// it. A `$` before anything else is left as it is.
    pub(super) fn expand(&self, text: &str) -> String {
        let mut expanded = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find('$') {
            expanded.push_str(&rest[..at]);
            let after = &rest[at + 1..];
            let end = after
                .find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
                .unwrap_or(after.len());
            let name = &after[..end];
            let starts_as_a_name =
                name.starts_with(|ch: char| ch.is_ascii_alphabetic() || ch == '_');
            let Some(mut value) = self.memory.get(name).filter(|_| starts_as_a_name) else {
                expanded.push('$');
                expanded.push_str(name);
                rest = &after[end..];
                continue;
            };
            // `$name.key` goes into a table, and `$name.2` into a list,
            // for as long as there is something of that name in it.
            let mut used = end;
            while let Some(inside) = after[used..].strip_prefix('.') {
                let key_end = inside
                    .find(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
                    .unwrap_or(inside.len());
                let key = &inside[..key_end];
                let found = match value {
                    serde_json::Value::Object(fields) => fields.get(key),
                    serde_json::Value::Array(items) => key
                        .parse::<usize>()
                        .ok()
                        .and_then(|place| items.get(place.checked_sub(1)?)),
                    _ => None,
                };
                let Some(found) = found.filter(|_| !key.is_empty()) else {
                    break;
                };
                value = found;
                used += 1 + key_end;
            }
            match value {
                serde_json::Value::String(text) => expanded.push_str(text),
                // A list as its items, one after another.
                serde_json::Value::Array(items) => {
                    let shown: Vec<String> = (items.iter())
                        .map(|item| {
                            item.as_str()
                                .map_or_else(|| item.to_string(), str::to_owned)
                        })
                        .collect();
                    expanded.push_str(&shown.join(" "));
                }
                other => expanded.push_str(&other.to_string()),
            }
            rest = &after[used..];
        }
        expanded.push_str(rest);
        expanded
    }

    /// What there is of a kind, by what it is switched by: those made by
    /// the scripts, and for scripts, those the frontend told of.
    fn belongings(&self, kind: Kind) -> Vec<&Belongs> {
        match kind {
            Kind::Trigger => (self.triggers.iter().map(|matcher| &matcher.belongs))
                .chain(self.data_handlers.iter().map(|handler| &handler.belongs))
                .collect(),
            Kind::Alias => self
                .aliases
                .iter()
                .map(|matcher| &matcher.belongs)
                .collect(),
            Kind::Macro => (self.macros.values().flatten())
                .map(|bound| &bound.belongs)
                .collect(),
            Kind::Timer => self.timers.iter().map(|timer| &timer.belongs).collect(),
            Kind::Gauge => self.gauges.iter().map(|gauge| &gauge.belongs).collect(),
            Kind::Script => self.scripts.iter().collect(),
        }
    }

    /// The places there are of a kind, with the folders they are in, in
    /// alphabetical order.
    pub(super) fn place_names(&self, kind: Kind) -> Vec<String> {
        let places = (self.belongings(kind).into_iter())
            .filter_map(|belongs| belongs.place.as_deref())
            .flat_map(switches::places_up);
        let mut names: Vec<String> = places.map(str::to_owned).collect();
        names.sort();
        names.dedup();
        names
    }

    /// The tags there are, those anything carries and those switched off,
    /// in alphabetical order.
    pub(super) fn tag_names(&self) -> Vec<String> {
        let carried = (Kind::ALL.iter())
            .flat_map(|&kind| self.belongings(kind))
            .flat_map(|belongs| belongs.tags.iter())
            .map(|tag| tag_key(tag))
            .collect::<Vec<String>>();
        let mut names: Vec<String> = carried
            .into_iter()
            .chain(self.switches.tags.iter().cloned())
            .collect();
        names.retain(|name| !name.is_empty());
        names.sort();
        names.dedup();
        names
    }
}
