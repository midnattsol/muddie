//! The palette that Ctrl+K opens over the window: what the client does,
//! each by its name, and the places of the map. Type to find one, the
//! arrows choose, Enter does it, and Escape or a click anywhere else
//! closes it, with the game in view all along. What it answers is not put
//! among the lines of the game: a line of it is said in the palette, and a
//! list of things is shown there, to choose from.

use super::*;
use crate::theme::Weight;

mod acts;
mod answers;
mod chosen;
mod window;

/// Something the palette offers.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// The command choosing it carries out, for one of a list something
    /// answered; empty for one only to read.
    pub insert: String,
    /// How it is shown and said.
    pub usage: String,
    /// The group it is shown under; none for one of a list.
    pub group: String,
    /// What it is shown with: where a place is and how far, or what one
    /// of a list is.
    pub about: String,
    /// What choosing it does, if it is not a command to run.
    pub act: Option<Act>,
}

/// Something the palette can do that is not a command typed: go to a
/// view or a section, open the settings, connect to a profile.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// One of the session's views.
    View(View),
    /// A section of the editor.
    Section(crate::tab::automation::Section),
    /// Something the window does rather than the session.
    App(AppRequest),
    Reconnect,
    Disconnect,
    Find,
    /// Copies all the output, for those who do not choose it with the
    /// pointer.
    CopyOutput,
    /// Starts or stops writing the session to a file.
    Log,
    /// Switches the voice on or off.
    Speech,
    /// Reads the channel of this name aloud, or keeps it quiet.
    ReadChannel(String, bool),
    /// Shows or hides the panel with this number.
    Panel(u32),
    /// Goes to the room of this number; or, asked for the way, says it.
    Place(String),
    /// Does what a script offered to do with the map, chosen by this.
    MapAction(String),
    /// Puts a setting a plugin declared, by whose and which, to a value,
    /// as JSON.
    Setting(String, String, String),
    /// Carries out one of Muddie's commands, offered under a name of its
    /// own.
    Run(String),
    /// Asks, in the palette's field, what something is to be done with.
    Ask(Asking),
    /// What was asked, given: the answer chosen or typed.
    Answer(String),
    /// Opens the appearance of this room, or of the whole map.
    Look(Option<muddie_mapper::RoomId>),
    /// Shows the rooms of every area on the map, or only the one shown.
    AllAreas,
    /// What a script offered to choose from, chosen: by where it is.
    Chose(usize),
}

/// Something to do that needs a word more, asked in the palette's field:
/// what is asked, the command it completes, and what is offered to choose
/// from as it is typed.
#[derive(Debug, Clone, PartialEq)]
pub struct Asking {
    pub(super) title: String,
    pub(super) command: String,
    pub(super) offers: Offers,
}

impl Asking {
    /// What to ask, the command it completes, and what to offer.
    pub(super) fn new(title: &str, command: &str, offers: Offers) -> Self {
        Self {
            title: title.to_owned(),
            command: command.to_owned(),
            offers,
        }
    }

    /// Asks which area to show on the map, to look at it.
    pub(in crate::tab) fn area_to_show() -> Self {
        Self::new(tr("The area to show"), "/map show-area ", Offers::Areas)
    }
}

/// What is offered as an answer, as it is typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offers {
    /// Nothing: what is typed is the answer.
    Nothing,
    /// The places of the map.
    Places,
    /// The rooms' marks.
    Marks,
    /// The exits of the room the player is in.
    Exits,
    /// The plugins installed.
    Plugins,
    /// The areas of the map.
    Areas,
    /// What a script offered to choose from.
    Choice,
}

impl Act {
    /// Whether it is among the few the palette offers before anything is
    /// typed: what is done most, in the game.
    fn is_front(&self) -> bool {
        match self {
            Act::Run(command) => [
                "/map where",
                "/map near",
                "/map stop",
                "/map explore",
                "/map undo",
            ]
            .contains(&command.as_str()),
            Act::Reconnect | Act::Speech | Act::MapAction(_) | Act::Setting(..) => true,
            _ => false,
        }
    }
}

/// What a session asks the window to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppRequest {
    NewSession,
    CloseSession,
    /// The settings, at this page.
    Settings(crate::app::Section),
    /// The Profiles window.
    Profiles,
    /// Asks for the name, and the game, of a new profile.
    NewProfile,
    Shortcuts,
    About,
    /// Something done with the saved profile of this name.
    Profile(crate::app::ProfileAction, String),
    /// Keeps this session, which has none, as a profile.
    SaveAsProfile,
    /// Asks whether to download a plugin from this address, and install it
    /// in this profile, then does.
    InstallPlugin {
        address: String,
        profile: Option<String>,
    },
    /// Asks whether to remove this plugin from this profile, then does.
    RemovePlugin {
        name: String,
        profile: Option<String>,
    },
    /// Plays with the saved profile of this name: in this session if it
    /// is not connected, else in a new one.
    Play(String),
    /// Looks for newer official plugins now.
    UpdatePlugins,
    /// Puts a setting a plugin declared, by whose and which, to a value as
    /// JSON, in every session of the profile.
    PluginSetting(String, String, String),
}

/// What a command said: a line of text, and for a thing that can be
/// chosen, what it is and the command that choosing it runs.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub text: String,
    pub about: String,
    pub run: Option<String>,
}

impl Tab {
    /// Opens the palette of commands, or closes it.
    pub fn toggle_palette(&mut self) {
        self.palette.set_open(!self.palette.open);
    }

    /// Keeps what was run from the palette, to offer it first with nothing
    /// typed: the last few, each once.
    fn remember_chosen(&mut self, item: Item) {
        const RECENT: usize = 5;
        let recent = &mut self.palette.recent;
        // Keep the original entry when a recent command is run again.
        // In particular, a command typed by the player has no group.
        let item = match recent.iter().position(|known| known.act == item.act) {
            Some(at) => recent.remove(at),
            None => item,
        };
        recent.insert(0, item);
        recent.truncate(RECENT);
    }

    /// What the palette offers: what the last thing done listed, until
    /// something is typed; while it asks, what may answer it; else what can
    /// be done and the places of the map, as typed, or with nothing typed
    /// what was done last and the few most used.
    pub(super) fn palette_items(&mut self) -> Rc<[Item]> {
        if self.palette.query.is_empty()
            && let Some(results) = &self.palette.results
        {
            return results.clone();
        }
        // What was answered is read alone, till something is typed.
        if self.palette.query.is_empty() && self.palette.message.is_some() {
            return Rc::default();
        }
        if let Some(asking) = &self.palette.asking {
            let query = self.palette.query.trim().to_lowercase();
            return self.answers(asking.offers, &query).into();
        }
        // Worked out when what is typed, the map or where the player is
        // changes, not every frame: the places listed say how far.
        let (revision, here) = {
            let map = self.map.borrow();
            (map.revision(), map.current().map(|room| room.id))
        };
        if let Some(((known, rev, room), items)) = &self.palette.cache
            && *known == self.palette.query
            && *rev == revision
            && *room == here
        {
            return items.clone();
        }
        let key = (self.palette.query.clone(), revision, here);
        let query = self.palette.query.trim().to_lowercase();
        let acts = self.palette_acts();
        let named = |item: &Item| {
            let words = format!("{} {} {}", item.usage, item.about, item.group).to_lowercase();
            query.split_whitespace().all(|word| words.contains(word))
        };
        let mut items: Vec<Item> = match query.is_empty() {
            // With nothing typed, what was done last, and the few most used.
            true => self.palette.front_items(acts),
            false => acts.into_iter().filter(named).collect(),
        };
        if !query.is_empty() {
            items.extend(self.palette_places(&query));
        }
        order_by_relevance(&mut items, &query);
        let items: Rc<[Item]> = items.into();
        self.palette.cache = Some((key, items.clone()));
        items
    }

    /// What may answer what is asked, of what it offers, as typed.
    fn answers(&self, offers: Offers, query: &str) -> Vec<Item> {
        let answer = |name: String, about: String| Item {
            insert: name.clone(),
            usage: name.clone(),
            group: String::new(),
            about,
            act: Some(Act::Answer(name)),
        };
        let has = |name: &str| name.to_lowercase().contains(query);
        match offers {
            Offers::Nothing => Vec::new(),
            Offers::Places if query.is_empty() => Vec::new(),
            Offers::Places => (self.palette_places(query).into_iter())
                .filter_map(|item| match item.act {
                    // Shown by its name, answered by its number.
                    Some(Act::Place(number)) => Some(Item {
                        act: Some(Act::Answer(number)),
                        ..answer(item.usage, item.about)
                    }),
                    _ => None,
                })
                .collect(),
            Offers::Marks => (self.map.borrow().marks().iter())
                .filter(|(name, _)| has(name))
                .map(|(name, _)| answer(name.to_owned(), String::new()))
                .collect(),
            Offers::Exits => {
                let map = self.map.borrow();
                let ways: Vec<String> = (map.current().into_iter())
                    .flat_map(|room| room.exits.keys().cloned())
                    .collect();
                // Shown in words, answered by the exit's own key, which the
                // map knows whatever the language of the interface.
                (ways.iter())
                    .map(|way| (way, crate::mapview::direction_words(&map, way)))
                    .filter(|(_, word)| has(word))
                    .map(|(way, word)| Item {
                        act: Some(Act::Answer(way.clone())),
                        ..answer(word, String::new())
                    })
                    .collect()
            }
            Offers::Areas => (self.map.borrow().areas().into_iter())
                .filter(|name| has(name))
                .map(|name| answer(name.to_owned(), String::new()))
                .collect(),
            Offers::Choice => self.choice_items(query),
            Offers::Plugins => (self.plugins.iter())
                .filter(|plugin| plugin.is_git() && has(&plugin.name))
                .map(|plugin| answer(plugin.name.clone(), String::new()))
                .collect(),
        }
    }

    /// Asks, in the palette's field, what something is to be done with:
    /// the field is emptied, and named and said as what it asks.
    pub(super) fn ask(&mut self, asking: Asking) {
        self.voice.say_now(&asking.title);
        self.palette.reset_search();
        self.palette.focus = true;
        self.palette.open = true;
        self.palette.asking = Some(asking);
    }

    /// Stops asking, back to looking for something to do.
    pub(super) fn stop_asking(&mut self) {
        if self.palette.asking.is_some() {
            self.palette.reset_search();
            self.voice.say_now(tr("Back to the search."));
        }
    }

    /// Does what was asked, with the answer given.
    pub(super) fn answer(&mut self, answer: &str) {
        // What a script offers is chosen from the list, not typed.
        let choosing =
            (self.palette.asking.as_ref()).is_some_and(|asking| asking.offers == Offers::Choice);
        if choosing {
            return;
        }
        let Some(asking) = self.palette.asking.take() else {
            return;
        };
        let answer = answer.trim();
        let done = format!("{} {answer}", asking.title.trim_end_matches('…'));
        let line = format!("{}{answer}", asking.command);
        self.remember_chosen(Item {
            insert: String::new(),
            usage: done,
            group: String::new(),
            about: String::new(),
            act: Some(Act::Run(line.clone())),
        });
        self.run_chosen(&line, Some(asking.title));
    }

    /// What it answered stays in sight. A script may also have asked a
    /// new question while running the command.
    fn run_chosen(&mut self, line: &str, title: Option<String>) {
        self.run_command_from(line, true, title);
        if self.palette.message.is_none()
            && self.palette.results.is_none()
            && self.palette.asking.is_none()
        {
            self.palette.set_open(false);
        }
    }

    /// Does what choosing `item` means.
    fn choose(&mut self, item: &Item, ctx: &egui::Context) {
        match item.act.clone() {
            Some(Act::Ask(asking)) => self.ask(asking),
            Some(Act::Answer(answer)) => self.answer(&answer),
            Some(Act::Chose(index)) => {
                self.palette.set_open(false);
                self.end_choice(Some(index));
            }
            Some(Act::Run(line)) => {
                self.remember_chosen(item.clone());
                self.run_chosen(&line, Some(item.usage.clone()));
            }
            Some(act) => {
                self.remember_chosen(item.clone());
                self.palette.set_open(false);
                self.act(act, ctx);
            }
            // Something only to be read: done with the list.
            None if item.insert.is_empty() => self.palette.set_open(false),
            // What something done listed, to choose: it is done.
            None => self.run_chosen(&item.insert, None),
        }
    }
}

/// How well `item` answers what is typed: its name beginning so first,
/// then one of its words, then having it anywhere, then only what it says
/// of itself having it.
fn relevance(item: &Item, typed: &str) -> usize {
    if typed.is_empty() {
        return 0;
    }
    let name = item.usage.to_lowercase();
    if name.starts_with(typed) {
        0
    } else if (name.split(|c: char| !c.is_alphanumeric())).any(|word| word.starts_with(typed)) {
        1
    } else if name.contains(typed) {
        2
    } else {
        3
    }
}

/// Puts each group together, the groups by how well the best of each
/// answers what is typed and then in the order they first come, and in
/// each group the best first, as they came for the rest.
fn order_by_relevance(items: &mut Vec<Item>, typed: &str) {
    let mut groups: Vec<(String, usize)> = Vec::new();
    let mut ranked = Vec::with_capacity(items.len());
    for item in items.drain(..) {
        let score = relevance(&item, typed);
        let group = match groups.iter().position(|(name, _)| *name == item.group) {
            Some(at) => {
                groups[at].1 = groups[at].1.min(score);
                at
            }
            None => {
                groups.push((item.group.clone(), score));
                groups.len() - 1
            }
        };
        ranked.push((group, score, item));
    }
    // A stable sort preserves the original order of equally good matches.
    ranked.sort_by_key(|&(group, score, _)| (groups[group].1, group, score));
    items.extend(ranked.into_iter().map(|(_, _, item)| item));
}

/// What the palette's items are worked out from: what is typed, the
/// map's revision and the room the player is in.
type PaletteKey = (String, u64, Option<RoomId>);

/// The palette of commands: whether it is open, what is typed in it, what
/// it lists, and what the last command answered.
#[derive(Default)]
pub(super) struct Palette {
    pub(super) open: bool,
    /// The palette opened in this frame, by a press that is not to close it.
    pub(super) fresh: bool,
    pub(super) query: String,
    /// The palette's field is to take the keyboard, or its cursor to go
    /// to the end of what was put in it.
    pub(super) focus: bool,
    pub(super) cursor_end: bool,
    pub(super) cache: Option<(PaletteKey, Rc<[Item]>)>,
    pub(super) chosen: usize,
    /// The one chosen was chosen with the keys: the list is to be scrolled
    /// to it.
    pub(super) reveal: bool,
    /// What the command being carried out has said so far, and whether
    /// it said it could not do what was asked.
    pub(super) answer: Vec<commands::Said>,
    pub(super) answering: bool,
    pub(super) answer_failed: bool,
    /// What the last command listed, to choose from, under the command;
    /// or the line it answered, when it was run from the palette, and
    /// whether that line is of something that could not be done.
    pub(super) results: Option<Rc<[Item]>>,
    pub(super) title: Option<String>,
    /// The group said last, to say the next when it is another.
    pub(super) spoken_group: Option<String>,
    /// What was run from it last, newest first, to offer with nothing
    /// typed.
    pub(super) recent: Vec<commands::Item>,
    pub(super) message: Option<(String, bool)>,
    /// What is being asked in its field, while it asks.
    pub(super) asking: Option<Asking>,
    /// What a script offers to choose from, while it is offered.
    pub(super) choice: Option<chosen::Choice>,
    /// When what is typed last changed, until what it finds is said.
    pub(super) typed_at: Option<Instant>,
}

impl Palette {
    fn set_open(&mut self, open: bool) {
        self.reset_search();
        self.open = open;
        self.focus = open;
        // The click that opened the palette should not close it.
        self.fresh = open;
    }

    /// A new search or question never inherits a previous result, cursor
    /// position or pending announcement. The script callback, recent
    /// actions and any command currently running have their own lifetimes.
    fn reset_search(&mut self) {
        self.query.clear();
        self.chosen = 0;
        self.reveal = true;
        self.cursor_end = false;
        self.asking = None;
        self.results = None;
        self.title = None;
        self.message = None;
        self.spoken_group = None;
        self.typed_at = None;
        self.cache = None;
    }

    /// Move recent actions to the front, using their current labels and
    /// state. Only places and typed answers are outside the action list.
    fn front_items(&self, mut acts: Vec<Item>) -> Vec<Item> {
        let mut items = Vec::new();
        for last in &self.recent {
            let mut item = match acts.iter().position(|item| item.act == last.act) {
                Some(at) => acts.remove(at),
                None if last.group.is_empty() || matches!(last.act, Some(Act::Place(_))) => {
                    last.clone()
                }
                None => continue,
            };
            item.group = tr("Recent").to_owned();
            items.push(item);
        }
        items.extend(
            acts.into_iter()
                .filter(|item| item.act.as_ref().is_some_and(Act::is_front)),
        );
        items
    }
}
