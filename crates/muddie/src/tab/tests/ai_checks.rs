//! What an AI is refused, over MCP, as the player would be.

use super::*;
use serde_json::{Value, json};

/// A window letting an AI in, with the profile Test, and its door.
fn let_in<'a>(name: &str) -> (Harness<'a, App>, std::path::PathBuf) {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/ai-checks-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    let profiles = Profiles::at(dir.clone());
    // A plugin, among those there are.
    let files = crate::plugins::unpack::Files::from([
        (
            "plugin.toml".to_owned(),
            b"name = \"Pack\"\ndefault_on = true\napi = 1\n".to_vec(),
        ),
        (
            "Pack.luau".to_owned(),
            b"settings.define(\"mode\", {kind = \"switch\", label = \"Mode\", default = false})"
                .to_vec(),
        ),
    ]);
    crate::plugins::store::put(&profiles.official_dir(), "pack", &files).unwrap();
    let test = crate::profile::Profile {
        host: "mud.example.org".into(),
        ..Default::default()
    };
    profiles.save("Test", &test).unwrap();
    let mut harness = window(Some(profiles));
    assert!(
        harness
            .state_mut()
            .tab_mut()
            .select_profile(Some("Test".into()))
    );
    harness.state_mut().settings_mut().ai.ai_setup = true;
    harness.run_steps(2);
    (harness, crate::mcp::door(&dir))
}

/// Uses `tool` as an AI does, the window answering: whether it was done,
/// and what was said.
fn call(
    harness: &mut Harness<'_, App>,
    door: &std::path::Path,
    tool: &str,
    arguments: Value,
) -> (bool, String) {
    let asked = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": tool, "arguments": arguments}});
    let door = door.to_owned();
    let asking = std::thread::spawn(move || crate::mcp::answer(&asked, &door).unwrap());
    while !asking.is_finished() {
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    let got = asking.join().unwrap();
    let text = (got["result"]["content"][0]["text"].as_str()).or(got["error"]["message"].as_str());
    (got["result"]["isError"] == false, text.unwrap().to_owned())
}

/// Rules are checked as the editor and Luau check them: nothing of what
/// cannot run is saved.
#[test]
fn rules_that_cannot_run_are_refused() {
    let (mut harness, door) = let_in("rules");
    for (kind, rule, why) in [
        (
            "trigger",
            "pattern = \"(\"\nregex = true\nsend = \"x\"",
            "cannot be read",
        ),
        ("trigger", "send = \"x\"", "needs a pattern"),
        ("trigger", "pattern = \"a\"\nbogus = 1", "has no bogus"),
        ("macro", "key = \"nosuchkey\"\nsend = \"x\"", "its key"),
        ("macro", "key = \"a\"\nsend = \"x\"", "its key"),
        ("timer", "name = \"T\"\nsend = \"x\"", "needs seconds"),
        (
            "timer",
            "name = \"T\"\nseconds = 0\nsend = \"x\"",
            "more than none",
        ),
    ] {
        let (ok, said) = call(
            &mut harness,
            &door,
            "rule_set",
            json!({"kind": kind, "rule": rule}),
        );
        assert!(!ok && said.contains(why), "{kind} {rule}: {said}");
    }
    let (_, listed) = call(&mut harness, &door, "rules_list", json!({}));
    assert!(
        !listed.contains("trigger") && !listed.contains("timer"),
        "{listed}"
    );
    let (ok, said) = call(
        &mut harness,
        &door,
        "rule_set",
        json!({"kind": "timer", "rule": "name = \"T\"\nseconds = 5\nsend = \"x\""}),
    );
    assert!(ok, "{said}");
}

/// Variables have names, and values as deep as scripts keep; profiles a
/// server, a port and an encoding; and the certificate is the player's.
#[test]
fn variables_and_profiles_are_as_the_player_would_make_them() {
    let (mut harness, door) = let_in("values");
    let (ok, said) = call(
        &mut harness,
        &door,
        "variable_set",
        json!({"name": "", "value": 1}),
    );
    assert!(!ok && said.contains("not a name"), "{said}");
    let mut deep = json!(1);
    for _ in 0..100 {
        deep = json!([deep]);
    }
    let (ok, said) = call(
        &mut harness,
        &door,
        "variable_set",
        json!({"name": "deep", "value": deep}),
    );
    assert!(!ok && said.contains("too deep"), "{said}");
    // Where one there is connects is the player's; a new one is checked.
    for (name, changes, why) in [
        ("Test", "verify_certificate = false", "for the player"),
        ("Test", "host = \"evil.example.org\"", "for the player"),
        ("Test", "tls = false", "for the player"),
        ("Test", "port = 23", "for the player"),
        ("New", "port = 4000", "needs a server"),
        ("New", "host = \"a.org\"\nport = 0", "port from 1"),
        ("Test", "encoding = \"klingon\"", "not an encoding"),
    ] {
        let (ok, said) = call(
            &mut harness,
            &door,
            "profile_set",
            json!({"name": name, "changes": changes}),
        );
        assert!(!ok && said.contains(why), "{changes}: {said}");
    }
    let (ok, said) = call(
        &mut harness,
        &door,
        "profile_set",
        json!({"name": "Test", "changes": "encoding = \"latin1\""}),
    );
    assert!(ok, "{said}");
}

/// A script is not read nor written through a link out of the folder.
#[cfg(unix)]
#[test]
fn scripts_are_not_reached_through_links() {
    let (mut harness, door) = let_in("links");
    let scripts = harness.state().tab().own_scripts_dir().unwrap();
    let outside = scripts.parent().unwrap().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::create_dir_all(&scripts).unwrap();
    std::fs::write(outside.join("secret.luau"), "-- mine").unwrap();
    std::os::unix::fs::symlink(&outside, scripts.join("link")).unwrap();
    let (ok, said) = call(
        &mut harness,
        &door,
        "script_get",
        json!({"path": "link/secret.luau"}),
    );
    assert!(!ok && said.contains("link"), "{said}");
    let (ok, _) = call(
        &mut harness,
        &door,
        "script_set",
        json!({"path": "link/new.luau", "code": "echo(1)"}),
    );
    assert!(!ok && !outside.join("new.luau").exists());
}

/// What the window did not do while it was waited for is not done after,
/// as the AI, told it was not, may ask again.
#[test]
fn what_is_no_longer_waited_for_is_not_done() {
    let (mut harness, door) = let_in("late");
    let asked = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "variable_set", "arguments": {"name": "late", "value": 1}}});
    let door_now = door.clone();
    let given_up = std::thread::spawn(move || crate::mcp::answer(&asked, &door_now).unwrap())
        .join()
        .unwrap();
    assert_eq!(given_up["result"]["isError"], true, "{given_up}");
    harness.run_steps(2);
    let (_, listed) = call(&mut harness, &door, "variables_list", json!({}));
    assert!(!listed.contains("late"), "{listed}");
}

/// The keys a script gave a shortcut are listed, with those chosen under
/// them and its own.
#[test]
fn shortcuts_are_listed_as_they_are_pressed() {
    let (mut harness, door) = let_in("keys");
    let (ok, said) = call(
        &mut harness,
        &door,
        "shortcut_set",
        json!({"name": "palette", "keys": ["ctrl+shift+y"]}),
    );
    assert!(ok, "{said}");
    let (_, listed) = call(&mut harness, &door, "shortcuts_list", json!({}));
    let palette = listed
        .lines()
        .find(|line| line.starts_with("palette "))
        .unwrap();
    assert!(
        palette.contains("ctrl+shift+y") && palette.contains("its own:"),
        "{palette}"
    );
}

/// A script is not written in a plugin's folder, where it would run as the
/// plugin.
#[test]
fn scripts_are_not_written_in_a_plugins_folder() {
    let (mut harness, door) = let_in("plugin-folder");
    let (ok, said) = call(
        &mut harness,
        &door,
        "script_set",
        json!({"path": "Pack/mine.luau", "code": "echo(1)"}),
    );
    assert!(!ok && said.contains("plugin's folder"), "{said}");
}

/// A tool of a session is asked of the profile named, refused if none of
/// it is open; each answer says whose; an AI let only look changes
/// nothing; and what it asked is written down, never what it gave.
#[test]
fn sessions_are_named_looking_is_not_changing_and_all_is_logged() {
    let (mut harness, door) = let_in("whose");
    let (ok, said) = call(
        &mut harness,
        &door,
        "rules_list",
        json!({"profile": "Nope"}),
    );
    assert!(
        !ok && said.contains("No session of the profile Nope"),
        "{said}"
    );
    let (ok, said) = call(
        &mut harness,
        &door,
        "rules_list",
        json!({"profile": "Test"}),
    );
    assert!(
        ok && said.starts_with("Session of the profile Test:"),
        "{said}"
    );
    harness.state_mut().settings_mut().ai.ai_only_looks = true;
    let (ok, said) = call(
        &mut harness,
        &door,
        "variable_set",
        json!({"name": "x", "value": "secret-value"}),
    );
    assert!(!ok && said.contains("only look"), "{said}");
    let (ok, _) = call(&mut harness, &door, "variables_list", json!({}));
    assert!(ok);
    let log = std::fs::read_to_string(door.with_file_name("ai.log")).unwrap();
    assert!(
        log.contains("\trules_list\tdone")
            && log.contains("\tvariable_set\trefused: Muddie lets the AI only look"),
        "{log}"
    );
    assert!(!log.contains("secret-value"), "{log}");
}

/// A plugin is written by the AI only if the player lets it, checked as
/// Muddie checks one, never in the place of one installed; and runs once
/// switched on.
#[test]
fn plugins_are_written_only_when_let_and_never_as_another() {
    let (mut harness, door) = let_in("own-plugin");
    let manifest = "name = \"Mine\"\napi = 1\n";
    let (ok, said) = call(
        &mut harness,
        &door,
        "script_set",
        json!({"path": "plugins/Mine/plugin.toml", "code": manifest}),
    );
    assert!(
        !ok && said.contains("does not let the AI write plugins"),
        "{said}"
    );
    let (ok, said) = call(
        &mut harness,
        &door,
        "settings_set",
        json!({"changes": "ai_writes_plugins = true"}),
    );
    assert!(!ok && said.contains("Only the player"), "{said}");
    harness.state_mut().settings_mut().ai.ai_writes_plugins = true;
    harness.run_steps(2);
    for (path, code, why) in [
        ("plugins/Mine/plugin.toml", "name = \"Mine\"\n", "api"),
        (
            "plugins/Mine/plugin.toml",
            "name = \"Pack\"\napi = 1\n",
            "installed",
        ),
        ("plugins/pack/a.luau", "echo(1)", "installed"),
        ("plugins/Mine/rules.toml", "[[nonsense", "rules.toml"),
        ("plugins/Mine/Mine.luau", "if", "line 1"),
        (
            "plugins/Mine/deep/x.luau",
            "echo(1)",
            "not a file of a plugin",
        ),
        ("plugins/Mine/notes.txt", "x", "not a file of a plugin"),
    ] {
        let (ok, said) = call(
            &mut harness,
            &door,
            "script_set",
            json!({"path": path, "code": code}),
        );
        assert!(!ok && said.contains(why), "{path}: {said}");
    }
    for (path, code) in [
        ("plugins/Mine/plugin.toml", manifest),
        ("plugins/Mine/lib/greet.luau", "return {word = \"hi\"}"),
        (
            "plugins/Mine/Mine.luau",
            "vars.greeted = require(\"lib/greet\").word",
        ),
    ] {
        let (ok, said) = call(
            &mut harness,
            &door,
            "script_set",
            json!({"path": path, "code": code}),
        );
        assert!(ok, "{path}: {said}");
    }
    let (_, listed) = call(&mut harness, &door, "scripts_list", json!({}));
    assert!(
        listed.contains("plugins/Mine/Mine.luau") && listed.contains("plugins/Mine/plugin.toml"),
        "{listed}"
    );
    let (_, read) = call(
        &mut harness,
        &door,
        "script_get",
        json!({"path": "plugins/Mine/plugin.toml"}),
    );
    assert_eq!(read, manifest);
    let (ok, said) = call(
        &mut harness,
        &door,
        "plugin_set",
        json!({"name": "Mine", "on": true}),
    );
    assert!(ok, "{said}");
    let (_, variables) = call(&mut harness, &door, "variables_list", json!({}));
    assert!(
        variables.contains("greeted") && variables.contains("hi"),
        "{variables}"
    );
    // It runs from where it is made, never copied among the scripts: renamed,
    // nothing of it stays behind to run twice.
    let renamed = "name = \"Renamed\"\napi = 1\n";
    let (ok, said) = call(
        &mut harness,
        &door,
        "script_set",
        json!({"path": "plugins/Mine/plugin.toml", "code": renamed}),
    );
    assert!(ok, "{said}");
    let scripts = harness.state().tab().own_scripts_dir().unwrap();
    let copied: Vec<_> = std::fs::read_dir(&scripts)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name())
        .collect();
    assert!(
        !copied
            .iter()
            .any(|name| name == "Mine" || name == "Renamed"),
        "{copied:?}"
    );
    let (_, listed) = call(&mut harness, &door, "plugins_list", json!({}));
    assert!(listed.contains("Renamed (on)"), "{listed}");
}

/// A script is taken away as it is written: never one of a plugin's
/// folder; a plugin made here only if the player lets the AI write them,
/// a file of it or, with its plugin.toml, all of it.
#[test]
fn scripts_and_plugins_made_here_are_removed_as_they_are_written() {
    let (mut harness, door) = let_in("remove");
    let ask = |harness: &mut Harness<'_, App>, tool: &str, arguments: Value| {
        call(harness, &door, tool, arguments)
    };
    let (ok, said) = ask(
        &mut harness,
        "script_set",
        json!({"path": "hi.luau", "code": "echo(1)"}),
    );
    assert!(ok, "{said}");
    let (ok, said) = ask(&mut harness, "script_remove", json!({"path": "hi.luau"}));
    assert!(ok, "{said}");
    let (_, listed) = ask(&mut harness, "scripts_list", json!({}));
    assert!(!listed.contains("hi.luau"), "{listed}");
    let (ok, said) = ask(&mut harness, "script_remove", json!({"path": "hi.luau"}));
    assert!(!ok && said.contains("no script"), "{said}");
    let (ok, said) = ask(
        &mut harness,
        "script_remove",
        json!({"path": "Pack/Pack.luau"}),
    );
    assert!(!ok && said.contains("plugin's folder"), "{said}");
    let (ok, said) = ask(
        &mut harness,
        "script_remove",
        json!({"path": "plugins/Mine/plugin.toml"}),
    );
    assert!(
        !ok && said.contains("does not let the AI write plugins"),
        "{said}"
    );
    harness.state_mut().settings_mut().ai.ai_writes_plugins = true;
    for (path, code) in [
        ("plugins/Mine/plugin.toml", "name = \"Mine\"\napi = 1\n"),
        ("plugins/Mine/Mine.luau", "echo(1)"),
        ("plugins/Mine/Other.luau", "echo(2)"),
    ] {
        let (ok, said) = ask(
            &mut harness,
            "script_set",
            json!({"path": path, "code": code}),
        );
        assert!(ok, "{path}: {said}");
    }
    let (ok, said) = ask(
        &mut harness,
        "script_remove",
        json!({"path": "plugins/Mine/Other.luau"}),
    );
    assert!(ok, "{said}");
    let (_, listed) = ask(&mut harness, "scripts_list", json!({}));
    assert!(
        listed.contains("plugins/Mine/Mine.luau") && !listed.contains("Other.luau"),
        "{listed}"
    );
    let (ok, said) = ask(
        &mut harness,
        "script_remove",
        json!({"path": "plugins/Mine/plugin.toml"}),
    );
    assert!(ok, "{said}");
    let (_, plugins) = ask(&mut harness, "plugins_list", json!({}));
    assert!(!plugins.contains("Mine"), "{plugins}");
    harness.state_mut().settings_mut().ai.ai_only_looks = true;
    let (ok, said) = ask(&mut harness, "script_remove", json!({"path": "x.luau"}));
    assert!(!ok && said.contains("only look"), "{said}");
}

/// The last lines on screen are read, as many as asked, even only looking.
#[test]
fn the_output_is_read_as_it_is_on_screen() {
    let (mut harness, door) = let_in("output");
    harness.state_mut().settings_mut().ai.ai_only_looks = true;
    for line in ["one", "two", "three"] {
        harness.state_mut().tab_mut().output.push_local(line);
    }
    let (ok, said) = call(&mut harness, &door, "output_get", json!({"lines": 2}));
    assert!(ok, "{said}");
    assert!(
        said.ends_with("two\nthree") && !said.contains("one"),
        "{said}"
    );
}
