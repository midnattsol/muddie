//! Journeys a blind player makes with the keyboard alone.

use super::*;
use egui::accesskit::Role;

fn focused(harness: &Harness<'_, App>) -> Option<(Role, String)> {
    (harness.query_all(egui_kittest::kittest::by()))
        .find(|node| node.is_focused())
        .map(|node| {
            let node = node.accesskit_node();
            (node.role(), node.label().unwrap_or_default().to_string())
        })
}

/// First launch: the welcome says to write New profile in the palette,
/// and that is what the player does.
#[test]
fn new_profile_is_in_the_palette_as_the_welcome_says() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/journey-welcome-profiles");
    let _ = std::fs::remove_dir_all(&dir);
    let mut harness = window(Some(Profiles::at(dir.clone())));
    {
        let tab = harness.state_mut().tab_mut();
        tab.started = false;
        tab.voice.force_voice();
        tab.voice.pretend_reader = true;
    }
    harness.run_steps(4);
    let welcome = harness.state().tab().voice.said.join(" ");
    assert!(welcome.contains("New profile, in the palette"), "{welcome}");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::K);
    harness.run_steps(3);
    harness.event(egui::Event::Text("new profile".into()));
    harness.run_steps(3);
    harness.key_press(Key::Enter);
    harness.run_steps(4);
    let said = harness.state().tab().voice.said.clone();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "New profile")
            .is_some(),
        "no New profile dialog; focused {:?}; said {said:?}",
        focused(&harness)
    );
}

/// Escape in the editor goes back to the game, as its page says, from a
/// control that is not a field too.
#[test]
fn escape_on_a_control_of_the_editor_goes_back_to_the_game() {
    let mut harness = connected_demo_window();
    harness.state_mut().tab_mut().keys_to_the_line();
    harness.run_steps(3);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::E);
    harness.run_steps(4);
    assert_eq!(focused(&harness), Some((Role::Tab, "Triggers".into())));
    harness.key_press(Key::Escape);
    harness.run_steps(6);
    assert_eq!(
        (harness.state().tab().view(), focused(&harness)),
        (View::Game, Some((Role::TextInput, "Command".into())))
    );
}

/// Ctrl+W closes the session on screen; whoever cannot see the bar of
/// sessions hears which one is on screen now, as with Ctrl+Tab.
#[test]
fn closing_a_session_says_which_is_on_screen_now() {
    let mut harness = window(None);
    harness.state_mut().tab_mut().config.host = "first.example.org".into();
    harness.state_mut().tab_mut().voice.force_voice();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::T);
    harness.run_steps(3);
    {
        let tab = harness.state_mut().tab_mut();
        tab.started = true;
        tab.config.host = "second.example.org".into();
        tab.voice.force_voice();
    }
    harness.run_steps(3);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::W);
    harness.run_steps(4);
    let tab = harness.state().tab();
    assert_eq!(tab.title(), "first.example.org");
    assert!(
        tab.voice
            .said
            .iter()
            .any(|said| said.contains("first.example.org")),
        "said {:?}",
        tab.voice.said
    );
}

/// Changing sessions on a small screen should show the active tab and
/// leave the controls at the end of the bar accessible.
#[test]
fn narrow_window_keeps_sessions_and_messages_reachable() {
    let mut harness = window(None);
    let size = egui::vec2(640.0, 400.0);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    harness.set_size(size);
    for n in 1..=6 {
        if n > 1 {
            harness.key_press_modifiers(Modifiers::COMMAND, Key::T);
            harness.run_steps(2);
        }
        let tab = harness.state_mut().tab_mut();
        tab.config.host = format!("session-{n}.example.org");
        tab.started = true;
        harness.run_steps(3);
    }
    for expected in [6, 1, 2] {
        let title = format!("session-{expected}.example.org");
        assert_eq!(harness.state().tab().title(), title);
        let active = harness
            .query_all_by_role(Role::Tab)
            .find(|tab| {
                let node = tab.accesskit_node();
                node.is_selected() == Some(true)
                    && node.label().is_some_and(|label| label.starts_with(&title))
            })
            .unwrap()
            .rect();
        let add = harness
            .get_by_role_and_label(Role::Button, "New session")
            .rect();
        let messages = harness.get_by_label_contains("Messages").rect();
        for rect in [active, add, messages] {
            assert!(screen.contains_rect(rect), "{rect:?} outside {screen:?}");
        }
        assert!(
            active.right() < add.left() && add.right() < messages.left(),
            "{expected}: {active:?}, {add:?}, {messages:?}"
        );
        harness.key_press_modifiers(Modifiers::COMMAND, Key::Tab);
        harness.run_steps(5);
    }
}

/// A session out of sight that loses its connection says which it is:
/// "Disconnected" alone is taken for the session being played.
#[test]
fn a_session_out_of_sight_says_which_was_disconnected() {
    let mut harness = window(None);
    let (events, _sent) = {
        let app = harness.state_mut().tab_mut();
        app.config.host = "first.example.org".into();
        app.voice.force_voice();
        fake_connection(app)
    };
    events.send(Event::Connected).unwrap();
    harness.run_steps(3);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::T);
    harness.run_steps(3);
    harness.state_mut().tab_mut().started = true;
    harness.state_mut().tab_mut().config.host = "second.example.org".into();
    harness.run_steps(3);
    events
        .send(Event::Disconnected(Some("Connection reset".into())))
        .unwrap();
    harness.run_steps(3);
    let said = harness.state().tabs()[0].voice.said.clone();
    let told = said.iter().find(|said| said.contains("Disconnected"));
    assert!(
        told.is_some_and(|told| told.starts_with("first.example.org: "))
            && said
                .iter()
                .any(|said| said.ends_with("Reconnecting in 1 second.")),
        "said {said:?}"
    );
}

/// What was typed in the script editor just before the session is closed
/// (Ctrl+W) must reach the file, as closing the editor itself does.
#[test]
fn closing_the_session_keeps_what_was_just_typed_in_a_script() {
    let dir = std::env::temp_dir().join(format!("muddie-hunt-close-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let profiles = Profiles::at(dir.clone());
    profiles
        .save("Test", &crate::profile::Profile::default())
        .unwrap();
    let mut harness = window(Some(profiles));
    harness.set_size(egui::vec2(1400.0, 800.0));
    let app = harness.state_mut().tab_mut();
    assert!(app.select_profile(Some("Test".into())));
    app.open_automation(automation::SCRIPTS);
    app.add_script(None);
    harness.run_steps(3);
    harness.state_mut().tab_mut().editor.script_text = r#"macro("f9", "kick")"#.into();
    harness.run_steps(2);
    let path = harness.state().tab().editor.script_loaded.clone().unwrap();
    let (held, key) = crate::shortcuts::CLOSE_SESSION.first();
    harness.key_press_modifiers(held, key);
    harness.run_steps(2);
    // The session was closed: the one there now has no profile.
    assert_eq!(harness.state().tab().profile_name(), None);
    let written = std::fs::read_to_string(&path).unwrap_or_default();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(written, r#"macro("f9", "kick")"#);
}

/// A profile just made is filled in next: the keyboard is in its Host
/// field, not on the window's Close.
#[test]
fn a_profile_just_made_has_the_keyboard_in_its_host() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/journey-new-profile-host");
    let _ = std::fs::remove_dir_all(&dir);
    let mut harness = window(Some(Profiles::at(dir.clone())));
    harness.state_mut().tab_mut().voice.pretend_reader = true;
    harness.run_steps(3);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::K);
    harness.run_steps(3);
    harness.event(egui::Event::Text("new profile".into()));
    harness.run_steps(3);
    harness.key_press(Key::Enter);
    harness.run_steps(4);
    let create = harness.get_by_label("Create");
    create.focus();
    harness.run_steps(2);
    harness.key_press(Key::Enter);
    harness.run_steps(6);
    let made = Profiles::at(dir.clone()).names();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(made.len(), 1, "{made:?}");
    assert_eq!(focused(&harness), Some((Role::TextInput, "Host".into())));
}

/// F6 goes round the editor's parts as it does the game's: the sections,
/// the list, the details; Shift+F6 the other way.
#[test]
fn f6_goes_round_the_parts_of_the_editor() {
    let mut harness = window(None);
    harness.set_size(egui::vec2(1400.0, 800.0));
    let app = harness.state_mut().tab_mut();
    app.rules.triggers.push(trigger("attacks you", |rule| {
        rule.name = "Fight back".into();
    }));
    harness.key_press_modifiers(Modifiers::COMMAND, Key::E);
    harness.run_steps(4);
    assert_eq!(focused(&harness), Some((Role::Tab, "Triggers".into())));
    let mut went = Vec::new();
    for back in [false, false, false, true] {
        let modifiers = if back {
            Modifiers::SHIFT
        } else {
            Modifiers::NONE
        };
        harness.key_press_modifiers(modifiers, Key::F6);
        harness.run_steps(3);
        went.push(focused(&harness).map(|(_, name)| name));
    }
    let name = |text: &str| Some(text.to_owned());
    assert_eq!(
        went,
        [
            name("Fight back"),
            name("Name"),
            name("Triggers"),
            name("Name")
        ]
    );
}

#[test]
fn narrow_editor_scrolls_to_each_zone_and_keeps_the_preferred_list_width() {
    let mut harness = window(None);
    let size = egui::vec2(640.0, 400.0);
    harness.set_size(size);
    let tab = harness.state_mut().tab_mut();
    tab.editor.panes[1] = 365.0;
    tab.rules.triggers.push(trigger("attacks", |rule| {
        rule.name = "Fight back".into();
        rule.tags = (1..=15).map(|id| format!("tag {id}")).collect();
    }));
    harness.key_press_modifiers(Modifiers::COMMAND, Key::E);
    harness.run_steps(4);
    for expected in ["Triggers", "Fight back", "Name", "Triggers"] {
        let control = harness
            .query_all(egui_kittest::kittest::by())
            .find(|node| node.is_focused())
            .unwrap();
        assert_eq!(control.accesskit_node().label().as_deref(), Some(expected));
        let rect = control.rect();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        assert!(screen.contains_rect(rect), "{expected}: {rect:?}");
        if expected == "Name" {
            let delete = harness.get_by_role_and_label(Role::Button, "Delete").rect();
            assert!(
                screen.contains_rect(delete),
                "right of detail pane: {delete:?}"
            );
        }
        harness.key_press(Key::F6);
        harness.run_steps(4);
    }
    harness.set_size(egui::vec2(1400.0, 800.0));
    harness.run_steps(3);
    assert_eq!(harness.state().tab().layout().0[1], 365.0);
}

/// Zooming in should leave both the selected row and the keyboard hints visible.
#[test]
fn palette_keeps_the_result_and_keys_inside_a_short_window() {
    let mut harness = window(None);
    let size = egui::vec2(320.0, 200.0);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    harness.set_size(size);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::K);
    harness.run_steps(8);
    for key in [Key::ArrowDown, Key::PageDown, Key::ArrowUp] {
        let chosen = harness
            .query_all(egui_kittest::kittest::by().role(Role::ListItem))
            .find(|row| row.accesskit_node().is_selected() == Some(true))
            .unwrap();
        let hint = harness.get_by_label("close").rect();
        assert!(screen.contains_rect(hint), "keys: {hint:?}");
        let rect = chosen.rect();
        assert!(
            screen.contains_rect(rect) && rect.bottom() <= hint.top(),
            "result: {rect:?}"
        );
        harness.key_press(key);
        harness.run_steps(12);
    }
}

/// F6 on the welcome goes from where to play to the profiles, and back.
#[test]
fn f6_goes_from_the_address_to_the_profiles() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/journey-welcome-f6");
    let _ = std::fs::remove_dir_all(&dir);
    let profiles = Profiles::at(dir.clone());
    profiles
        .save("Reinos", &crate::profile::Profile::default())
        .unwrap();
    let mut harness = window(Some(profiles));
    harness.state_mut().tab_mut().started = false;
    let size = egui::vec2(320.0, 200.0);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    harness.set_size(size);
    harness.run_steps(4);
    let mut went = vec![focused(&harness).map(|(_, name)| name)];
    for _ in 0..2 {
        harness.key_press(Key::F6);
        harness.run_steps(3);
        let tab = harness
            .query_all(egui_kittest::kittest::by())
            .find(|node| node.is_focused())
            .unwrap();
        assert!(
            screen.contains_rect(tab.rect()),
            "focused control outside screen: {:?}",
            tab.rect()
        );
        went.push(focused(&harness).map(|(_, name)| name));
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(went[0].as_deref(), Some("Address"));
    assert!(
        went[1]
            .as_deref()
            .is_some_and(|name| name.starts_with("Reinos")),
        "{went:?}"
    );
    assert_eq!(went[2].as_deref(), Some("Address"));
}

/// Closing a session whose editor was never opened leaves the rules as
/// they are: there is nothing typed in it to save.
#[test]
fn closing_a_session_never_edited_keeps_the_rules() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/journey-close-keeps-rules");
    let _ = std::fs::remove_dir_all(&dir);
    let profiles = Profiles::at(dir.clone());
    profiles
        .save("Test", &crate::profile::Profile::default())
        .unwrap();
    let mut rules = crate::rules::Rules::default();
    rules.macros.push(crate::rules::Macro {
        send: "sur".into(),
        ..crate::rules::Macro::default()
    });
    rules.save(&profiles.rules_path(Some("Test"))).unwrap();
    let mut harness = window(Some(profiles.clone()));
    assert!(
        harness
            .state_mut()
            .tab_mut()
            .select_profile(Some("Test".into()))
    );
    harness.run_steps(2);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::W);
    harness.run_steps(2);
    let left = crate::rules::Rules::load(&profiles.rules_path(Some("Test"))).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(left.macros.len(), 1, "the rules were saved empty");
}

/// The command line is told to a screen reader by its name alone: the hint
/// seen in it while it is empty is not read, as NVDA reads it again each
/// time the line empties or changes, over and over in a game.
#[test]
fn the_command_line_has_no_hint_to_read() {
    let mut harness = connected_demo_window();
    for typed in ["", "look"] {
        harness.state_mut().tab_mut().input = typed.into();
        harness.state_mut().tab_mut().keys_to_the_line();
        harness.run_steps(3);
        let line = harness.get_by_label("Command");
        assert_eq!(line.accesskit_node().placeholder(), None, "{typed:?}");
    }
}

/// What an AI asks through `muddie --mcp`, while Settings lets it: done on
/// the session on screen as the player would, checked the same way, and
/// said; with the wrong key, or what cannot be, refused.
#[test]
fn an_ai_sets_up_muddie_while_it_is_let() {
    use serde_json::json;
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/journey-ai");
    let _ = std::fs::remove_dir_all(&dir);
    let profiles = Profiles::at(dir.clone());
    profiles
        .save("Test", &crate::profile::Profile::default())
        .unwrap();
    let mut harness = window(Some(profiles.clone()));
    assert!(
        harness
            .state_mut()
            .tab_mut()
            .select_profile(Some("Test".into()))
    );
    harness.state_mut().tab_mut().voice.force_voice();
    let door = crate::mcp::door(&dir);
    harness.run_steps(2);
    assert!(!door.exists(), "listening before it is let");
    harness.state_mut().settings_mut().ai.ai_setup = true;
    harness.run_steps(2);
    assert!(door.is_file());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&door).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    let mut call = |tool: &str, arguments: serde_json::Value| -> (bool, String) {
        let asked = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": tool, "arguments": arguments}});
        let door = door.clone();
        let asking = std::thread::spawn(move || crate::mcp::answer(&asked, &door).unwrap());
        while !asking.is_finished() {
            harness.step();
            std::thread::sleep(Duration::from_millis(5));
        }
        let got = asking.join().unwrap();
        // Refused before asking, as the schema says; else what came of it.
        let text = (got["result"]["content"][0]["text"].as_str())
            .or(got["error"]["message"].as_str())
            .unwrap()
            .to_owned();
        (got["result"]["isError"] == false, text)
    };
    // Settings: one changed, and one there is not refused.
    let (ok, said) = call("settings_set", json!({"changes": "timestamps = true"}));
    assert!(ok, "{said}");
    let (ok, said) = call("settings_set", json!({"changes": "no_such = 1"}));
    assert!(!ok && said.contains("no_such"), "{said}");
    // Keys: given, and refused where they would type.
    let (ok, said) = call(
        "shortcut_set",
        json!({"name": "palette", "keys": ["ctrl+shift+p"]}),
    );
    assert!(ok, "{said}");
    let (ok, said) = call("shortcut_set", json!({"name": "palette", "keys": ["p"]}));
    assert!(!ok, "{said}");
    // As on the Keys page: none another shortcut has, as the settings'.
    let settings = if cfg!(target_os = "macos") {
        "cmd+comma"
    } else {
        "ctrl+comma"
    };
    let (ok, said) = call(
        "shortcut_set",
        json!({"name": "palette", "keys": [settings]}),
    );
    assert!(!ok && said.contains("already used"), "{said}");
    // Rules, one at a time: added, changed, refused if unreadable, taken.
    let sur = "name = \"Sur\"\nkey = \"numpad2\"\nsend = \"sur\"\n";
    let (ok, said) = call("rule_set", json!({"kind": "macro", "rule": sur}));
    assert!(ok && said.contains("added"), "{said}");
    let (ok, said) = call(
        "rule_set",
        json!({"kind": "macro", "rule": sur.replace("\"sur\"", "\"s\"")}),
    );
    assert!(ok && said.contains("changed"), "{said}");
    let norte = "name = \"Norte\"\nkey = \"numpad8\"\nsend = \"norte\"\n";
    let (ok, said) = call("rule_set", json!({"kind": "macro", "rule": norte}));
    assert!(ok, "{said}");
    let (ok, said) = call("rule_set", json!({"kind": "macro", "rule": "name = 3"}));
    assert!(!ok, "{said}");
    let (ok, said) = call("rule_set", json!({"kind": "spell", "rule": sur}));
    assert!(!ok, "{said}");
    let (ok, listed) = call("rules_list", json!({}));
    assert!(
        ok && listed.contains("macro: Sur") && listed.contains("macro: Norte"),
        "{listed}"
    );
    let (ok, got) = call("rule_get", json!({"kind": "macro", "name": "Sur"}));
    assert!(ok && got.contains("send = \"s\""), "{got}");
    let (ok, said) = call("rule_remove", json!({"kind": "macro", "name": "Norte"}));
    assert!(ok, "{said}");
    let (ok, said) = call("rule_remove", json!({"kind": "macro", "name": "Norte"}));
    assert!(!ok, "{said}");
    // Scripts: one that does not compile is not written, nor one outside.
    let (ok, said) = call(
        "script_set",
        json!({"path": "ai/hi.luau", "code": "echo(\"hi\""}),
    );
    assert!(!ok && said.contains("Not written"), "{said}");
    let (ok, said) = call(
        "script_set",
        json!({"path": "../out.luau", "code": "echo(1)"}),
    );
    assert!(!ok, "{said}");
    let (ok, said) = call(
        "script_set",
        json!({"path": "ai/CON.luau", "code": "echo(1)"}),
    );
    assert!(!ok, "{said}");
    let code = "vars.greeting = \"hi\"";
    let (ok, said) = call("script_set", json!({"path": "ai/hi.luau", "code": code}));
    assert!(ok, "{said}");
    let (ok, listed) = call("scripts_list", json!({}));
    assert!(ok && listed.contains("ai/hi.luau"), "{listed}");
    let (ok, got) = call("script_get", json!({"path": "ai/hi.luau"}));
    assert!(ok && got == code, "{got}");
    // Variables, set and read; Luau tried, and its errors told.
    let (ok, said) = call("variable_set", json!({"name": "volume", "value": 40}));
    assert!(ok, "{said}");
    let (ok, listed) = call("variables_list", json!({}));
    assert!(ok && listed.contains("volume = 40"), "{listed}");
    let (ok, said) = call("luau_run", json!({"code": "echo(vars.volume + 2)"}));
    assert!(ok && said.contains("42"), "{said}");
    let (ok, said) = call("luau_run", json!({"code": "error(\"broken\")"}));
    assert!(!ok && said.contains("broken"), "{said}");
    // Sounds, by the names scripts play them by.
    let sounds = profiles.sound_dirs(Some("Test"))[0].join("combat");
    std::fs::create_dir_all(&sounds).unwrap();
    std::fs::write(sounds.join("hit.ogg"), b"").unwrap();
    let (ok, listed) = call("sounds_list", json!({}));
    assert!(
        ok && listed.contains("combat/hit.ogg") && !listed.lines().any(|line| line == "combat"),
        "{listed}"
    );
    // Profiles: one made, one changed, its plugins left to plugin_set.
    let (ok, said) = call(
        "profile_set",
        json!({"name": "Reinos", "changes": "host = \"reinosdeleyenda.es\"\nport = 23\n[session]\nreconnect = false\n"}),
    );
    assert!(ok && said.contains("made"), "{said}");
    let (ok, got) = call("profile_get", json!({"name": "Reinos"}));
    assert!(
        ok && got.contains("reinosdeleyenda.es") && !got.contains("plugins_on"),
        "{got}"
    );
    let (ok, said) = call(
        "profile_set",
        json!({"name": "Reinos", "changes": "plugins_on = [\"x\"]"}),
    );
    assert!(!ok, "{said}");
    let (ok, said) = call(
        "profile_set",
        json!({"name": "Reinos", "changes": "colour = 1"}),
    );
    assert!(!ok, "{said}");
    let misspelt = "[session]\nrecconect = true";
    let (ok, said) = call(
        "profile_set",
        json!({"name": "Reinos", "changes": misspelt}),
    );
    assert!(!ok && said.contains("session.recconect"), "{said}");
    let (ok, listed) = call("profiles_list", json!({}));
    assert!(
        ok && listed.contains("Reinos: reinosdeleyenda.es:23"),
        "{listed}"
    );
    let reinos = profiles.load("Reinos").unwrap();
    assert!(!reinos.session.reconnect);
    // The player alone lets an AI in, or not.
    let (ok, said) = call("settings_set", json!({"changes": "ai_setup = false"}));
    assert!(!ok, "{said}");
    let (ok, shown) = call("settings_get", json!({}));
    assert!(
        ok && !shown.contains("ai_setup") && !shown.contains("[shortcuts]"),
        "{shown}"
    );
    let (ok, reference) = call("reference_get", json!({"part": "types"}));
    assert!(ok && reference.contains("declare"), "{reference}");
    let (ok, plugins) = call("plugins_list", json!({}));
    assert!(ok, "{plugins}");
    // What it did is there, and was said.
    let app = harness.state();
    assert!(app.settings().timestamps);
    assert_eq!(app.settings().shortcuts["palette"], "ctrl+shift+p");
    let saved = crate::rules::Rules::load(&profiles.rules_path(Some("Test"))).unwrap();
    assert_eq!(saved.macros.len(), 1);
    let said = app.tab().voice.said.join(" | ");
    assert!(
        said.contains("An AI changed the settings: timestamps."),
        "{said}"
    );
    assert!(
        said.contains("An AI changed the rules: macro Sur."),
        "{said}"
    );
    assert!(
        said.contains("An AI took away from the rules: macro Norte."),
        "{said}"
    );
    assert!(said.contains("An AI made the profile Reinos."), "{said}");
    // The wrong key is refused.
    let wrong = {
        use std::io::{BufRead, Write};
        let open: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&door).unwrap()).unwrap();
        let port = open["port"].as_u64().unwrap() as u16;
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        writeln!(stream, "{}", json!({"key": "nope", "tool": "settings_get"})).unwrap();
        let mut line = String::new();
        std::io::BufReader::new(stream)
            .read_line(&mut line)
            .unwrap();
        line
    };
    assert!(wrong.contains("not Muddie's"), "{wrong}");
    // Not let any more: it stops listening, and the door goes.
    harness.state_mut().settings_mut().ai.ai_setup = false;
    harness.run_steps(2);
    assert!(!door.exists());
    crate::shortcuts::configure(&std::collections::BTreeMap::new());
    let _ = std::fs::remove_dir_all(&dir);
}
