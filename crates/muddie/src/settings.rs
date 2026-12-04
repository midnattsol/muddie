//! Preferences that apply to every session, kept in `settings.toml`.

use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Default number of scrollback lines kept per session.
pub const DEFAULT_SCROLLBACK: usize = 20_000;

/// What speaks, if anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpeechOutput {
    /// Nothing.
    Off,
    /// The screen reader in use, while one is running: what it says also
    /// reaches a braille display. With none, nothing is said.
    #[default]
    Reader,
    /// The system's own voice, with or without a screen reader.
    Voice,
}

/// The sixteen colours the MUD's text is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MudColours {
    /// Saturated, as a game's colours are meant to look.
    #[default]
    Vivid,
    /// The theme's own, toned down to go with it.
    Soft,
    /// The plain colours of a terminal.
    Classic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeName {
    /// The default: neutral charcoal, with no colour of its own.
    #[default]
    Dark,
    /// Soft, warm darks with a mauve accent.
    Mocha,
    /// Blue-violet with an amber accent.
    Dusk,
    /// Deep blues with a blue accent.
    TokyoNight,
    /// Cool blue-greys with a frost accent.
    Nord,
    /// Neutral greys with a blue accent.
    Graphite,
    Light,
    /// Pure black and white with saturated colours, for low vision.
    Contrast,
}

/// User-facing preferences shared across sessions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub theme: ThemeName,
    /// The code of the interface's language, such as `es`; `en` for
    /// English, empty to follow the system.
    pub language: String,
    /// The colours of the MUD's text, whatever the theme.
    pub mud_colours: MudColours,
    /// Size of the output's text, in points.
    pub font_size: f32,
    /// A TrueType or OpenType file to use for the output instead of the
    /// built-in monospace font; empty for the built-in one.
    pub font_file: String,
    /// Which face of `font_file` is meant, for files that hold several.
    pub font_index: u32,
    /// The family of an installed font to use for the output instead of
    /// the built-in one; empty for the built-in one.
    pub font_family: String,
    /// How far apart the lines of the output are: 1 is the font's own.
    pub line_spacing: f32,
    /// How large the interface is drawn: 1 is its natural size.
    pub ui_scale: f32,
    /// Lines of output kept per session.
    pub scrollback_lines: usize,
    /// Speech rate from -100 (slowest) to 100 (fastest); 0 is the voice's
    /// own default.
    pub speech_rate: i32,
    /// Language code the voice speaks in, such as `es`; empty for the
    /// system's default.
    pub speech_language: String,
    /// What speaks, if anything.
    pub speech: SpeechOutput,
    /// A new line of the game cuts short what is being said, rather than
    /// waiting for it: for fast games, where what came before is old.
    pub speech_interrupts: bool,
    /// What is said on the MUD's channels is said aloud too, with the
    /// channel's name before it.
    pub speech_channels: bool,
    /// Prompts are read as they come.
    pub speech_prompts: bool,
    /// Show the time each line arrived.
    pub timestamps: bool,
    /// Leave a command in the command line after sending it, selected:
    /// Enter sends it again, and typing replaces it.
    pub keep_command: bool,
    /// The official plugins are looked for, and brought up to date, each
    /// time Muddie starts.
    pub update_plugins: bool,
    /// A newer Muddie is looked for each time it starts, and offered.
    pub update_muddie: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: ThemeName::default(),
            language: String::new(),
            mud_colours: MudColours::default(),
            font_size: 15.0,
            font_file: String::new(),
            font_index: 0,
            font_family: String::new(),
            line_spacing: 1.0,
            ui_scale: 1.0,
            scrollback_lines: DEFAULT_SCROLLBACK,
            speech_rate: 0,
            speech_language: String::new(),
            speech: SpeechOutput::default(),
            speech_interrupts: false,
            speech_channels: true,
            speech_prompts: true,
            timestamps: false,
            keep_command: false,
            update_plugins: true,
            update_muddie: true,
        }
    }
}

/// Security policy controlling what an AI may do through `muddie --mcp`.
/// Kept separate from [`Preferences`] so MCP `settings_set` cannot touch it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AiPolicy {
    /// An AI may set Muddie up through `muddie --mcp` (see crate::mcp).
    pub ai_setup: bool,
    /// The AI let in may only look: read what there is, change nothing.
    pub ai_only_looks: bool,
    /// The AI let in may write plugins of its own, never one installed.
    pub ai_writes_plugins: bool,
}

/// Persisted UI geometry and disclosure state remembered across sessions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowState {
    /// The widths of the automation view's first two panes.
    pub automation_panes: [f32; 2],
    /// How tall the editors of commands and of scripts were made, in
    /// points; 0 fits them to what they hold.
    pub code_heights: [f32; 2],
    /// The editor's folders left open, for each profile by its name (none
    /// for a session with no profile): the others are closed.
    pub open_folders: BTreeMap<String, Vec<(crate::rules::Kind, String)>>,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            automation_panes: [190.0, 320.0],
            code_heights: [0.0; 2],
            open_folders: BTreeMap::new(),
        }
    }
}

/// Missing fields take their defaults: a file need have only what was
/// changed. Flattened so `settings.toml` keeps its flat top-level schema;
/// table-valued fields (`open_folders`, `shortcuts`) stay last so TOML
/// never emits values after tables.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(flatten)]
    pub prefs: Preferences,
    #[serde(flatten)]
    pub ai: AiPolicy,
    #[serde(flatten)]
    pub window: WindowState,
    /// Muddie's shortcuts pressed with other keys than their own, by their
    /// name: see [`crate::shortcuts::configure`].
    pub shortcuts: BTreeMap<String, String>,
}

impl Deref for Settings {
    type Target = Preferences;

    fn deref(&self) -> &Self::Target {
        &self.prefs
    }
}

impl DerefMut for Settings {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.prefs
    }
}

impl Settings {
    /// Reads the settings file. A missing file gives the defaults; a file
    /// that cannot be understood is an error, so it is not overwritten.
    pub fn load(path: &Path) -> Result<Self, String> {
        crate::whole::load_toml(path)
    }

    /// Puts the settings file at `path`, which could not be read, aside
    /// beside it, so that what is in it is not lost when the settings are
    /// saved: where it went, if it could be.
    pub fn set_aside(path: &Path) -> Option<PathBuf> {
        let name = path.file_name()?.to_string_lossy().into_owned();
        let aside = (1..100)
            .map(|number| match number {
                1 => path.with_file_name(format!("{name}.unread")),
                _ => path.with_file_name(format!("{name}.unread-{number}")),
            })
            .find(|aside| !aside.exists())?;
        std::fs::rename(path, &aside).ok().map(|()| aside)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        crate::whole::save_toml(self, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_default_when_missing() {
        let path = std::env::temp_dir().join(format!(
            "muddie-settings-{}/settings.toml",
            std::process::id()
        ));
        assert_eq!(Settings::load(&path).unwrap(), Settings::default());
        let settings = Settings {
            prefs: Preferences {
                theme: ThemeName::Contrast,
                language: "es".to_owned(),
                font_size: 18.5,
                timestamps: true,
                ..Preferences::default()
            },
            ..Settings::default()
        };
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), settings);
        std::fs::write(&path, "theme = \"light\"\n").unwrap();
        let partial = Settings::load(&path).unwrap();
        assert_eq!((partial.theme, partial.font_size), (ThemeName::Light, 15.0));
        // Older files, with nothing of it, update the plugins.
        assert!(partial.update_plugins);
        std::fs::write(&path, "update_plugins = false\n").unwrap();
        assert!(!Settings::load(&path).unwrap().update_plugins);
        std::fs::write(&path, "theme = \"plaid\"\n").unwrap();
        assert!(Settings::load(&path).is_err());
        // Put aside, and again: neither is lost.
        let aside = Settings::set_aside(&path).unwrap();
        assert_eq!(aside, path.with_file_name("settings.toml.unread"));
        assert!(!path.exists());
        std::fs::write(&path, "theme = \"tartan\"\n").unwrap();
        let again = Settings::set_aside(&path).unwrap();
        assert_eq!(again, path.with_file_name("settings.toml.unread-2"));
        assert_eq!(
            std::fs::read_to_string(&aside).unwrap(),
            "theme = \"plaid\"\n"
        );
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn flat_toml_backwards_compatible_round_trip_across_split_structs() {
        let legacy_toml = r#"
theme = "nord"
language = "es"
mud_colours = "soft"
font_size = 16.5
scrollback_lines = 50000
timestamps = true
ai_setup = true
ai_only_looks = true
ai_writes_plugins = false
automation_panes = [210.0, 360.0]
code_heights = [120.0, 240.0]

[open_folders]
MyMUD = [["trigger", "Combat"]]

[shortcuts]
palette = "Ctrl+Shift+P"
"#;
        let parsed: Settings = toml::from_str(legacy_toml).unwrap();
        assert_eq!(parsed.prefs.theme, ThemeName::Nord);
        assert_eq!(parsed.theme, ThemeName::Nord);
        assert_eq!(parsed.language, "es");
        assert_eq!(parsed.mud_colours, MudColours::Soft);
        assert_eq!(parsed.font_size, 16.5);
        assert_eq!(parsed.scrollback_lines, 50_000);
        assert!(parsed.timestamps);
        assert!(parsed.ai.ai_setup);
        assert!(parsed.ai.ai_only_looks);
        assert!(!parsed.ai.ai_writes_plugins);
        assert_eq!(parsed.window.automation_panes, [210.0, 360.0]);
        assert_eq!(parsed.window.code_heights, [120.0, 240.0]);
        assert_eq!(
            parsed.window.open_folders.get("MyMUD"),
            Some(&vec![(crate::rules::Kind::Trigger, "Combat".to_owned())])
        );
        assert_eq!(
            parsed.shortcuts.get("palette").map(String::as_str),
            Some("Ctrl+Shift+P")
        );

        // Serializing back must keep flat top-level keys (no [prefs]/[ai]/[window] tables)
        // and round-trip identically even when both table fields are populated.
        let serialized = toml::to_string_pretty(&parsed).unwrap();
        assert!(!serialized.contains("[prefs]"), "{serialized}");
        assert!(!serialized.contains("[ai]"), "{serialized}");
        assert!(!serialized.contains("[window]"), "{serialized}");
        assert!(serialized.contains("theme = \"nord\""), "{serialized}");
        assert!(serialized.contains("ai_setup = true"), "{serialized}");
        assert!(serialized.contains("automation_panes ="), "{serialized}");
        assert!(serialized.contains("[open_folders]"), "{serialized}");
        assert!(serialized.contains("[shortcuts]"), "{serialized}");

        let reparsed: Settings = toml::from_str(&serialized).unwrap();
        assert_eq!(reparsed, parsed);
    }

    #[test]
    fn partial_toml_fills_defaults_for_each_group() {
        let partial: Settings = toml::from_str("ai_setup = true\n").unwrap();
        assert!(partial.ai.ai_setup);
        assert!(!partial.ai.ai_only_looks);
        assert_eq!(partial.scrollback_lines, DEFAULT_SCROLLBACK);
        assert_eq!(partial.window, WindowState::default());
        assert!(partial.shortcuts.is_empty());
    }
}
