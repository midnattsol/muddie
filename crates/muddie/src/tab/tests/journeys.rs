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
    harness.state_mut().tab_mut().host = "first.example.org".into();
    harness.state_mut().tab_mut().voice.force_voice();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::T);
    harness.run_steps(3);
    {
        let tab = harness.state_mut().tab_mut();
        tab.started = true;
        tab.host = "second.example.org".into();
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

/// A session out of sight that loses its connection says which it is:
/// "Disconnected" alone is taken for the session being played.
#[test]
fn a_session_out_of_sight_says_which_was_disconnected() {
    let mut harness = window(None);
    let (events, _sent) = {
        let app = harness.state_mut().tab_mut();
        app.host = "first.example.org".into();
        app.voice.force_voice();
        fake_connection(app)
    };
    events.send(Event::Connected).unwrap();
    harness.run_steps(3);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::T);
    harness.run_steps(3);
    harness.state_mut().tab_mut().started = true;
    harness.state_mut().tab_mut().host = "second.example.org".into();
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
    harness.run_steps(4);
    let mut went = vec![focused(&harness).map(|(_, name)| name)];
    for _ in 0..2 {
        harness.key_press(Key::F6);
        harness.run_steps(3);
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

/// A newer Muddie out is offered once, read aloud, and with a key got
/// ready, to be put in place on leaving; the time after, it is said.
#[test]
fn a_newer_muddie_is_offered_got_ready_and_said() {
    use crate::upgrade::Installed;
    let mut harness = window(None);
    harness.state_mut().tab_mut().voice.force_voice();
    let installer = b"an installer".to_vec();
    let name = "muddie-windows-x86_64-setup.exe";
    let sums = format!("{}  {name}\n", {
        use sha2::Digest;
        sha2::Sha256::digest(&installer)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    });
    let server = crate::upgrade::serve(std::collections::BTreeMap::from([
        (format!("/v9.9.9/{name}"), installer),
        ("/v9.9.9/SHA256SUMS".to_owned(), sums.into_bytes()),
    ]));
    let work = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/journey-upgrade/update");
    let _ = std::fs::remove_dir_all(work.parent().unwrap());
    {
        let upgrades = harness.state_mut().upgrades_for_tests();
        upgrades.installed = Some(Installed::Windows {
            folder: "C:/Muddie".into(),
        });
        upgrades.work = Some(work.clone());
        upgrades.source.downloads = server;
    }
    harness.state_mut().offer_upgrade_for_tests("9.9.9");
    harness.run_steps(3);
    let said = harness.state().tab().voice.said.join(" | ");
    assert!(said.contains("Muddie 9.9.9 is out."), "{said}");
    // In the corner, with its two buttons, named.
    harness.get_by_role_and_label(Role::Button, "Not now");
    harness
        .get_by_role_and_label(Role::Button, "Bring up to date")
        .click();
    harness.run_steps(2);
    let waited = Instant::now();
    while harness.state_mut().upgrades_for_tests().ready.is_none()
        && waited.elapsed() < Duration::from_secs(10)
    {
        std::thread::sleep(Duration::from_millis(20));
        harness.run_steps(1);
    }
    let ready = harness
        .state_mut()
        .upgrades_for_tests()
        .ready
        .clone()
        .unwrap();
    assert_eq!(ready.version, "9.9.9");
    assert!(harness.state_mut().upgrades_for_tests().offered.is_none());
    let said = harness.state().tab().voice.said.join(" | ");
    assert!(said.contains("Muddie 9.9.9 is ready"), "{said}");
    // Put in place and started again: said once.
    std::fs::write(
        work.with_extension("done"),
        crate::plugins::version::CURRENT,
    )
    .unwrap();
    harness.state_mut().say_brought_up_for_tests();
    harness.run_steps(2);
    let said = harness.state().tab().voice.said.join(" | ");
    let _ = std::fs::remove_dir_all(work.parent().unwrap());
    assert!(
        said.contains(&format!(
            "Muddie brought up to date: {}.",
            crate::plugins::version::CURRENT
        )),
        "{said}"
    );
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
    harness.state_mut().settings_mut().ai_setup = true;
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
        let text = got["result"]["content"][0]["text"]
            .as_str()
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
    // Rules, read and put in place, saved.
    let (ok, rules) = call("rules_get", json!({}));
    assert!(ok, "{rules}");
    let macro_rule = "[[macro]]\nname = \"Sur\"\nkey = \"numpad2\"\nsend = \"sur\"\n";
    let with_macro = format!("{}\n{macro_rule}", rules.replace("macro = []\n", ""));
    let (ok, said) = call("rules_set", json!({"rules": with_macro}));
    assert!(ok, "{said}");
    let (ok, said) = call("rules_set", json!({"rules": "[[macro]]\nname = 3"}));
    assert!(!ok, "{said}");
    // Scripts: one that does not compile is not written, nor one outside.
    let (ok, said) = call(
        "script_write",
        json!({"path": "ai/hi.luau", "code": "echo(\"hi\""}),
    );
    assert!(!ok && said.contains("Not written"), "{said}");
    let (ok, said) = call(
        "script_write",
        json!({"path": "../out.luau", "code": "echo(1)"}),
    );
    assert!(!ok, "{said}");
    let (ok, said) = call(
        "script_write",
        json!({"path": "ai/hi.luau", "code": "echo(\"hi\")"}),
    );
    assert!(ok, "{said}");
    let (ok, listed) = call("scripts_list", json!({}));
    assert!(ok && listed.contains("ai/hi.luau"), "{listed}");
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
    assert!(said.contains("An AI changed the rules."), "{said}");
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
    harness.state_mut().settings_mut().ai_setup = false;
    harness.run_steps(2);
    assert!(!door.exists());
    crate::shortcuts::configure(&std::collections::BTreeMap::new());
    let _ = std::fs::remove_dir_all(&dir);
}
