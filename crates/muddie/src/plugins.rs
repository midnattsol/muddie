//! Plugins: what makes Muddie know the ways of a MUD, so that the client
//! itself knows those of none. Some come with Muddie; some are official,
//! downloaded by Muddie, which keeps them up to date; others are downloaded
//! by the player from a git repository. All are the same thing: scripts,
//! and the rules they bring, so far gauges.
//!
//! A plugin is installed in a profile when it is first switched on there:
//! its scripts in a folder of the profile's named after it, its gauges
//! among the profile's in a folder of the same name, all in sight in the
//! editor and the profile's to change. Switched off, those folders are; it
//! is not installed again unless asked, and then what it installed is put
//! back as it came. One for a MUD is offered when that MUD is connected to.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::profile::Profiles;

#[cfg(test)]
pub mod fixture;
pub mod git;
mod judge;
pub use judge::{Verdict, judge};
pub mod official;
pub mod store;
pub mod unpack;
pub mod version;

/// A text a plugin gives, as one alone or by language code, as
/// `{ en = "Map", es = "Mapa" }`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum Texts {
    One(String),
    ByLanguage(BTreeMap<String, String>),
}

impl Default for Texts {
    fn default() -> Self {
        Texts::One(String::new())
    }
}

impl Texts {
    /// In the language of the interface, as scripts' texts are chosen.
    pub fn shown(&self) -> String {
        match self {
            Texts::One(text) => text.clone(),
            Texts::ByLanguage(texts) => {
                let texts: Vec<(String, String)> = texts.clone().into_iter().collect();
                muddie_script::in_interface_language(&texts).unwrap_or_default()
            }
        }
    }

    /// In English, or the one there is: what never changes with the
    /// language of the interface.
    fn english(&self) -> String {
        match self {
            Texts::One(text) => text.clone(),
            Texts::ByLanguage(texts) => (texts.get("en").or_else(|| texts.values().next()))
                .cloned()
                .unwrap_or_default(),
        }
    }
}

/// Whether `name` can be the folder a plugin is installed in: one folder,
/// inside the profile's scripts, on every system; not `..`, nor a path.
/// The name a plugin gives itself in `manifest`, the text of its
/// `plugin.toml`, in English: the folder it is installed in, and what it
/// is called wherever it is told of. Read without the rest being
/// understood, as a newer plugin may say what this Muddie does not know;
/// its id if it gives none that can be a folder's.
pub fn named(manifest: &str, id: &str) -> String {
    let table = toml::from_str::<toml::Table>(manifest).ok();
    let name = match table.as_ref().and_then(|table| table.get("name")) {
        Some(toml::Value::String(name)) => Some(name.as_str()),
        Some(toml::Value::Table(names)) => names.get("en").and_then(toml::Value::as_str),
        _ => None,
    };
    match name {
        Some(name) if valid_folder(name) => name.to_owned(),
        _ => id.to_owned(),
    }
}

/// Whether a plugin made for the API `api` can run here: what is wrong if
/// not.
pub fn api_fits(api: u32) -> Result<(), String> {
    let here = muddie_script::API;
    match api {
        0 => Err(format!(
            "its plugin.toml says no api: it must say api = {here}"
        )),
        api if api == here => Ok(()),
        api if api > here => Err(format!(
            "it is made for the API {api}, newer than this Muddie's: bring Muddie up to date"
        )),
        api => Err(format!(
            "it is made for the API {api}, which this Muddie no longer has"
        )),
    }
}

fn valid_folder(name: &str) -> bool {
    let wrong = |ch: char| {
        ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
    };
    name == name.trim()
        && !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('.')
        && !name.ends_with('.')
        && !name.chars().any(wrong)
        && !crate::whole::reserved(name)
}

/// What a plugin says of itself, in its `plugin.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Manifest {
    /// What it is called; in English, the folder it is installed in.
    pub name: Texts,
    /// What it does.
    pub about: Texts,
    /// On in a profile until switched off, rather than off until
    /// switched on.
    pub default_on: bool,
    /// The MUDs it is for: part of the address of one, or the name one
    /// gives itself, to be offered when they are connected to.
    pub hosts: Vec<String>,
    pub names: Vec<String>,
    /// The least version of Muddie it is made for, as `0.4.0`. One that
    /// needs a newer Muddie than this is kept, and not updated.
    pub muddie: Option<String>,
    /// The API of scripts it is made for (see [`muddie_script::API`]): 0
    /// if it says none.
    pub api: u32,
    /// The folder of the web its sounds are in, an `https` address: they
    /// are not part of it, but fetched as they are needed, and kept.
    pub sounds: Option<String>,
    /// Its own version, as `1.2.0`, shown with it.
    pub version: Option<String>,
    /// The plugins it needs on, by their folders: switched on with it, and
    /// it switched off with any of them.
    pub depends: Vec<String>,
}

/// The plugins to switch for `plugin` to be `on`, `on` itself the last:
/// on, with those it needs that are off, each before what needs it; off,
/// with those on that need it, after. Refused if it needs one there is
/// not.
pub fn switched_with(
    plugins: &[Plugin],
    plugin: &Plugin,
    on: bool,
    is_on: impl Fn(&Plugin) -> bool,
) -> Result<Vec<Plugin>, String> {
    let mut switched: Vec<Plugin> = Vec::new();
    match on {
        true => needed(plugins, plugin, &is_on, &mut switched)?,
        false => {
            let mut going = vec![plugin.clone()];
            // Each that needs one going goes too, until none more does.
            while let Some(more) = (plugins.iter()).find(|other| {
                is_on(other)
                    && !going.iter().any(|gone| gone.id == other.id)
                    && (other.manifest.depends.iter())
                        .any(|named| going.iter().any(|gone| gone.is_named(named)))
            }) {
                going.push(more.clone());
            }
            switched.extend(going.into_iter().skip(1));
            switched.push(plugin.clone());
        }
    }
    Ok(switched)
}

/// Puts in `switched` what `plugin` needs that is off, deepest first, and
/// it last.
fn needed(
    plugins: &[Plugin],
    plugin: &Plugin,
    is_on: &impl Fn(&Plugin) -> bool,
    switched: &mut Vec<Plugin>,
) -> Result<(), String> {
    if switched.iter().any(|known| known.id == plugin.id) {
        return Ok(());
    }
    // Put first, so that two that need each other end.
    switched.push(plugin.clone());
    for named in &plugin.manifest.depends {
        let Some(need) = plugins.iter().find(|other| other.is_named(named)) else {
            return Err(crate::i18n::trf(
                "it needs the plugin {0}, which is not installed",
                &[named],
            ));
        };
        if !is_on(need) {
            needed(plugins, need, is_on, switched)?;
        }
    }
    // It after what it needs.
    let at = switched
        .iter()
        .position(|known| known.id == plugin.id)
        .unwrap_or_default();
    let it = switched.remove(at);
    switched.push(it);
    Ok(())
}

/// A plugin that comes with the program: its folder, and its files as
/// they are written in it.
pub struct Included {
    pub id: &'static str,
    pub manifest: &'static str,
    pub scripts: &'static [(&'static str, &'static str)],
    pub rules: &'static str,
}

/// What many MUDs send the same way, after those that did it first.
pub const STANDARD: &str = "standard";

pub const INCLUDED: [Included; 1] = [Included {
    id: STANDARD,
    manifest: include_str!("../plugins/standard/plugin.toml"),
    scripts: &[(
        "standard.luau",
        include_str!("../plugins/standard/standard.luau"),
    )],
    rules: include_str!("../plugins/standard/rules.toml"),
}];

/// Where a plugin comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// With Muddie, in the program itself.
    Included,
    /// An official one, downloaded and kept up to date by Muddie.
    Official,
    /// Downloaded by the player from a git repository.
    Git,
}

/// A plugin, from wherever it comes: what it is known by, which is the
/// folder it comes in; what it says of itself; and its scripts and rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plugin {
    pub id: String,
    /// The folder it is installed in, in a profile: its name in English.
    pub name: String,
    pub manifest: Manifest,
    /// Its scripts, each by the name of its file.
    pub scripts: Vec<(String, String)>,
    /// Its rules, as in a profile's `rules.toml`.
    pub rules: String,
    pub origin: Origin,
    /// Why its plugin.toml cannot be read, if it cannot: it is not run.
    pub unread: Option<String>,
}

impl Plugin {
    /// One made of its files: what it says of itself, if it says it, its
    /// scripts and its rules. A manifest that cannot be read is taken as
    /// none, and why kept, to be said when it would run.
    fn made(
        id: &str,
        manifest: &str,
        scripts: Vec<(String, String)>,
        rules: String,
        origin: Origin,
    ) -> Self {
        let name = named(manifest, id);
        let (manifest, unread) = match toml::from_str::<Manifest>(manifest) {
            Ok(manifest) => (manifest, None),
            Err(error) => (Manifest::default(), Some(error.message().to_owned())),
        };
        Self {
            id: id.to_owned(),
            name,
            manifest,
            scripts,
            rules,
            origin,
            unread,
        }
    }

    /// One kept in `folder`: its `.luau` files, its `plugin.toml` and its
    /// `rules.toml`, if it has them. `None` if it has no script.
    pub fn from_folder(folder: &Path, origin: Origin) -> Option<Self> {
        let id = folder.file_name()?.to_str()?.to_owned();
        // Only files of its own: a link, as git keeps them, could point to
        // any file of the player's.
        let plain = |path: &Path| std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file());
        // Its scripts, and its modules in lib.
        let luau_in = |inside: &str| -> Vec<(String, String)> {
            let found = std::fs::read_dir(folder.join(inside))
                .into_iter()
                .flatten()
                .flatten();
            (found.map(|entry| entry.path()))
                .filter(|path| {
                    path.extension().is_some_and(|ending| ending == "luau") && plain(path)
                })
                .filter_map(|path| {
                    let file = path.file_name()?.to_str()?.to_owned();
                    let named = if inside.is_empty() {
                        file
                    } else {
                        format!("{inside}/{file}")
                    };
                    Some((named, std::fs::read_to_string(&path).ok()?))
                })
                .collect()
        };
        let mut scripts = luau_in("");
        scripts.extend(luau_in("lib"));
        if scripts.is_empty() {
            return None;
        }
        scripts.sort();
        let read = |file: &str| {
            let path = folder.join(file);
            match plain(&path) {
                true => std::fs::read_to_string(path).unwrap_or_default(),
                false => String::new(),
            }
        };
        Some(Self::made(
            &id,
            &read("plugin.toml"),
            scripts,
            read("rules.toml"),
            origin,
        ))
    }

    /// Whether the player downloaded it from git, to update and remove.
    pub fn is_git(&self) -> bool {
        self.origin == Origin::Git
    }

    /// What it is called, as shown.
    pub fn shown_name(&self) -> String {
        match self.manifest.name.shown() {
            shown if shown.trim().is_empty() => self.name.clone(),
            shown => shown,
        }
    }

    /// What it does, as shown; for one from git that says nothing, where
    /// it came from.
    pub fn about(&self) -> String {
        match self.manifest.about.shown() {
            about if about.trim().is_empty() && self.is_git() => {
                crate::i18n::tr("Downloaded from a git repository.").to_owned()
            }
            about => about,
        }
    }

    /// The folder its scripts and gauges are put in, which is what it is
    /// called.
    pub fn folder(&self) -> &str {
        &self.name
    }

    /// Its rules, read; or what is wrong with them.
    pub fn read_rules(&self) -> Result<crate::rules::Rules, String> {
        toml::from_str(&self.rules).map_err(|error| error.to_string())
    }

    /// Whether it is on until switched off.
    pub fn default_on(&self) -> bool {
        self.manifest.default_on
    }

    /// A mark of what it is made of, to tell when the one there is is not
    /// the one installed: the same on every build.
    pub fn fingerprint(&self) -> String {
        // FNV-1a, which does not change between builds as the standard
        // hasher may.
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let parts = (self.scripts.iter()).flat_map(|(name, code)| [name.as_str(), code.as_str()]);
        for part in parts.chain([self.rules.as_str()]) {
            for byte in part.bytes().chain([0]) {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        format!("{hash:016x}")
    }

    /// Whether it is on in a profile that lists these as switched on and
    /// off: one on unless asked not is on unless in `off`, and the other
    /// way round.
    pub fn is_on(&self, on: &[String], off: &[String]) -> bool {
        let listed = |list: &[String]| list.contains(&self.id);
        if self.default_on() {
            !listed(off)
        } else {
            listed(on)
        }
    }

    /// What it is, as shown with its switch: what it does, and its version
    /// if it says it.
    pub fn about_and_version(&self) -> String {
        match &self.manifest.version {
            Some(version) => crate::i18n::trf("{0} Version {1}.", &[&self.about(), version]),
            None => self.about(),
        }
    }

    /// Whether it is `named`: by its id or its folder.
    pub fn is_named(&self, named: &str) -> bool {
        self.id == named || self.name.eq_ignore_ascii_case(named)
    }

    /// Switches it in those lists, writing down only what differs from
    /// how it is to begin with.
    pub fn switch(&self, on: &mut Vec<String>, off: &mut Vec<String>, wanted: bool) {
        on.retain(|id| *id != self.id);
        off.retain(|id| *id != self.id);
        match (self.default_on(), wanted) {
            (false, true) => on.push(self.id.clone()),
            (true, false) => off.push(self.id.clone()),
            _ => {}
        }
    }

    /// Whether it is made for a MUD, by its address or by the name it
    /// gives itself; either may be empty if it is not known.
    fn is_for(&self, host: &str, name: &str) -> bool {
        let (host, name) = (host.trim().to_lowercase(), name.trim().to_lowercase());
        let hosts = &self.manifest.hosts;
        let by_host =
            !host.is_empty() && hosts.iter().any(|part| host.contains(&part.to_lowercase()));
        let by_name = !name.is_empty()
            && (self.manifest.names.iter()).any(|known| name == known.to_lowercase());
        by_host || by_name
    }
}

/// What is in `folder` that may be a plugin: not what is hidden, as one
/// being written, or put aside, is.
pub fn folders(folder: &Path) -> impl Iterator<Item = PathBuf> {
    (std::fs::read_dir(folder).into_iter().flatten().flatten())
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .map(|entry| entry.path())
}

/// The plugins in the folders of `folder`, in the order of their names.
fn scan(folder: &Path, origin: Origin) -> Vec<Plugin> {
    let mut found: Vec<Plugin> = folders(folder)
        .filter_map(|path| Plugin::from_folder(&path, origin))
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

/// Every plugin there is: those that come with Muddie, then the official
/// ones, then those the player downloaded from git, each in the order of
/// their names. Of two with the same id, the one that comes with Muddie
/// wins, and then the one from git.
pub fn all(profiles: Option<&Profiles>) -> Vec<Plugin> {
    let mut plugins: Vec<Plugin> = INCLUDED.iter().map(Plugin::from).collect();
    let Some(profiles) = profiles else {
        #[cfg(test)]
        fixture::add_to(&mut plugins);
        return plugins;
    };
    let git = scan(&profiles.plugins_dir(), Origin::Git);
    let mut official = scan(&profiles.official_dir(), Origin::Official);
    #[cfg(test)]
    fixture::add_to(&mut official);
    official.retain(|plugin| !git.iter().any(|other| other.id == plugin.id));
    for plugin in official.into_iter().chain(git) {
        if !plugins.iter().any(|known| known.id == plugin.id) {
            plugins.push(plugin);
        }
    }
    plugins
}

/// The one that comes with Muddie of this id.
pub fn included(id: &str) -> Option<Plugin> {
    INCLUDED
        .iter()
        .find(|plugin| plugin.id == id)
        .map(Plugin::from)
}

impl From<&Included> for Plugin {
    fn from(included: &Included) -> Self {
        let scripts = (included.scripts.iter())
            .map(|(name, code)| ((*name).to_owned(), (*code).to_owned()))
            .collect();
        Self::made(
            included.id,
            included.manifest,
            scripts,
            included.rules.to_owned(),
            Origin::Included,
        )
    }
}

/// The plugin made for a MUD, among `plugins`.
pub fn for_mud<'a>(plugins: &'a [Plugin], host: &str, name: &str) -> Option<&'a Plugin> {
    plugins.iter().find(|plugin| plugin.is_for(host, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plugin that says what this Muddie does not understand, as a newer
    /// one may, is installed by the name it gives itself, the one it is
    /// told of by when it is downloaded.
    #[test]
    fn a_plugin_is_named_alike_however_much_of_it_is_understood() {
        let manifest = "name = { en = \"Reinos\", es = \"Reinos\" }\nhosts = \"one, as a newer one writes it\"\n";
        let plugin = Plugin::made(
            "reinos-id",
            manifest,
            Vec::new(),
            String::new(),
            Origin::Official,
        );
        assert_eq!(plugin.name, "Reinos");
        assert_eq!(named(manifest, "reinos-id"), "Reinos");
        assert_eq!(named("name = \"a/b\"", "id"), "id");
    }

    #[test]
    fn a_plugin_is_installed_in_a_folder_of_the_scripts_whatever_it_is_called() {
        let manifest = "name = \"../../fuera\"\n";
        let files: unpack::Files = [
            ("plugin.toml".to_owned(), manifest.as_bytes().to_vec()),
            ("init.luau".to_owned(), b"echo('x')".to_vec()),
        ]
        .into_iter()
        .collect();
        assert!(matches!(judge::judge(&files), judge::Verdict::Refused(_)));
        // Come from elsewhere, it is installed by its id.
        let plugin = Plugin::made("x", manifest, Vec::new(), String::new(), Origin::Git);
        assert_eq!(plugin.folder(), "x");
        for wrong in ["..", ".", "/etc", "a/b", "a\\b", "C:", " a", "", "con."] {
            assert!(!valid_folder(wrong), "{wrong:?}");
        }
        for right in ["Reinos de Leyenda", "Aardwolf", "Mapa (es)"] {
            assert!(valid_folder(right), "{right:?}");
        }
    }

    #[test]
    fn a_mud_is_known_by_its_address_or_its_name() {
        let plugins = all(None);
        let found = |host, name| for_mud(&plugins, host, name).map(|plugin| plugin.id.as_str());
        assert_eq!(found("rlmud.org", ""), Some("reinos-de-leyenda"));
        assert_eq!(found("", "Reinos de Leyenda"), Some("reinos-de-leyenda"));
        assert_eq!(
            found("MUD.ReinosDeLeyenda.es", ""),
            Some("reinos-de-leyenda")
        );
        assert_eq!(found("mud.example.org", "Another MUD"), None);
        assert_eq!(found("", ""), None);
        // Every one has an id of its own, its scripts can be run and its
        // rules read.
        let mut ids: Vec<&str> = INCLUDED.iter().map(|plugin| plugin.id).collect();
        ids.dedup();
        assert_eq!(ids.len(), INCLUDED.len());
        let engine = muddie_script::Engine::new(Default::default()).unwrap();
        for plugin in &INCLUDED {
            for (name, code) in plugin.scripts {
                assert_eq!(engine.check(code), None, "{} {name}", plugin.id);
            }
            let rules: crate::rules::Rules = toml::from_str(plugin.rules).unwrap();
            let manifest: Manifest = toml::from_str(plugin.manifest).unwrap();
            assert!(!manifest.name.shown().is_empty(), "{}", plugin.id);
            assert!(plugin.rules.is_empty() || !rules.gauges.is_empty());
        }
        // What they are made of marks each.
        let reinos = fixture::reinos();
        assert_ne!(
            reinos.fingerprint(),
            included(STANDARD).unwrap().fingerprint()
        );
        assert_eq!(reinos.fingerprint(), reinos.fingerprint());
    }

    /// A link in a downloaded repository, named as a script, is not
    /// followed out of the plugin's folder.
    #[cfg(unix)]
    #[test]
    fn a_linked_script_is_not_read_outside_the_plugin() {
        let dir = std::env::temp_dir().join(format!("muddie-plugin-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let plugin = dir.join("pack");
        std::fs::create_dir_all(&plugin).unwrap();
        std::fs::write(dir.join("secret"), "-----BEGIN OPENSSH PRIVATE KEY-----").unwrap();
        std::fs::write(plugin.join("main.luau"), "-- x").unwrap();
        std::os::unix::fs::symlink(dir.join("secret"), plugin.join("key.luau")).unwrap();
        let found = Plugin::from_folder(&plugin, Origin::Git).unwrap();
        let read: Vec<&str> = found
            .scripts
            .iter()
            .map(|(_, code)| code.as_str())
            .collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(
            !read.iter().any(|code| code.contains("PRIVATE KEY")),
            "read through a link: {read:?}"
        );
    }
}
